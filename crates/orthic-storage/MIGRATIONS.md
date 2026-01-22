# Database Schema Management

Orthic uses a two-phase migration system that combines declarative schema definitions with incremental migrations.

## Directory Structure

```
crates/orthic-storage/
├── schema/              # Declarative table definitions
│   ├── shared/          # Common tables (org, workspaces, teams, audit)
│   ├── gateway/         # Gateway tables (providers, routes, usage, chat)
│   └── user/            # User service tables (users, auth, identity, rbac)
├── migrations/          # Incremental migrations (complex changes)
│   └── NNN_description.sql
└── src/bin/migrate.rs   # Migration tool
```

## How It Works

The `orthic-migrate` binary runs two phases:

### Phase 1: Schema Synchronization

Reads all `.sql` files from `schema/` directories and:
- **Creates missing tables** - If a table doesn't exist, executes the CREATE TABLE
- **Adds missing columns** - If a table exists but has new columns in the schema file, adds them via ALTER TABLE

Execution order respects foreign key dependencies: `shared` → `gateway` → `user`

### Phase 2: Incremental Migrations

Reads `.sql` files from `migrations/` directory and:
- Tracks applied migrations in `_orthic_migrations` table
- Executes migrations in filename order (sort by prefix)
- Skips already-applied migrations

## When to Use Each

| Change Type | Where to Put It |
|-------------|-----------------|
| New table | `schema/{domain}/new_table.sql` |
| New column | Add to existing `schema/` file |
| Complex ALTER (modify column type) | `migrations/NNN_description.sql` |
| Add index on existing table | `migrations/NNN_description.sql` |
| Data migration | `migrations/NNN_description.sql` |
| Drop column/table | `migrations/NNN_description.sql` |

## Migration File Naming

Use sequential numbering with descriptive names:

```
001_add_provider_key_selection.sql
002_add_usage_indexes.sql
003_migrate_legacy_routes.sql
```

## Running Migrations

### Local Development

```bash
# Set database URL
export DATABASE_URL=postgres://user:pass@localhost:5432/orthic

# Run from project root
cargo run -p orthic-storage --bin migrate
```

### Docker

```bash
docker run --rm \
  -e DATABASE_URL=postgres://user:pass@host:5432/orthic \
  orthic/migrate:latest
```

### Kubernetes

The Helm chart includes a migration Job that runs before deployments:

```bash
helm install orthic deploy/helm/orthic \
  --set secrets.database.url=postgres://...
```

## Schema File Guidelines

### Table Definition

```sql
-- Gateway: Table Name
-- Tables: table_name
-- Brief description of what this table stores

CREATE TABLE table_name (
    id VARCHAR(32) PRIMARY KEY,
    workspace_id VARCHAR(64) NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    organization_id VARCHAR(64) NOT NULL,  -- Denormalized for efficient queries

    -- Group related columns with comments
    name VARCHAR(255) NOT NULL,
    enabled BOOLEAN NOT NULL DEFAULT true,

    -- Timestamps
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- Indexes
CREATE INDEX idx_table_workspace ON table_name(workspace_id);
CREATE INDEX idx_table_name ON table_name(name);

-- Comments
COMMENT ON TABLE table_name IS 'Description';
COMMENT ON COLUMN table_name.column IS 'Column description';
```

### Adding a New Column

Edit the existing schema file. The migration tool will detect and add it:

```sql
-- Before
CREATE TABLE routes (
    id VARCHAR(32) PRIMARY KEY,
    name VARCHAR(64) NOT NULL
);

-- After (add new column)
CREATE TABLE routes (
    id VARCHAR(32) PRIMARY KEY,
    name VARCHAR(64) NOT NULL,
    description TEXT  -- NEW: will be auto-added
);
```

### Incremental Migration

For changes that can't be expressed declaratively:

```sql
-- migrations/002_add_route_description_index.sql

-- Add partial index for non-null descriptions
CREATE INDEX CONCURRENTLY IF NOT EXISTS idx_routes_description
ON routes(description) WHERE description IS NOT NULL;
```

## Limitations

1. **Column modifications not auto-detected** - Changing a column type requires a migration
2. **Column drops not auto-detected** - Removing columns requires a migration
3. **No automatic rollback** - Write idempotent migrations with `IF NOT EXISTS` / `IF EXISTS`

## Idempotent Migrations

Always write migrations that can be safely re-run:

```sql
-- Good: Idempotent
ALTER TABLE routes ADD COLUMN IF NOT EXISTS description TEXT;
CREATE INDEX IF NOT EXISTS idx_routes_desc ON routes(description);

-- Bad: Will fail on re-run
ALTER TABLE routes ADD COLUMN description TEXT;
CREATE INDEX idx_routes_desc ON routes(description);
```

## Troubleshooting

### Check Applied Migrations

```sql
SELECT * FROM _orthic_migrations ORDER BY applied_at;
```

### Force Re-run a Migration

```sql
-- Remove from tracking (migration will run again)
DELETE FROM _orthic_migrations WHERE filename = '001_xxx.sql';
```

### Schema Mismatch

If the migration tool reports errors, check:
1. Foreign key dependencies (does referenced table exist?)
2. Column type compatibility
3. Constraint violations in existing data
