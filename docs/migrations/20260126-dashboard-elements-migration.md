# Dashboard Elements Migration

## Overview

This migration transforms the custom dashboard storage from separate `panels[]` and `rows[]` arrays to a unified Grafana-style `elements[]` array.

## Changes

### Backend

1. **No backward compatibility layer** - Backend directly stores and returns the new `elements[]` format
2. **Database migration** - Automatically converts existing dashboards during deployment
3. **Backup fields** - Legacy `panels` and `rows` are backed up as `_legacy_panels` and `_legacy_rows` for rollback safety

### Frontend

1. **Unified element-based CRUD** - New methods: `addElement()`, `deleteElement()`, `moveElement()`
2. **Simplified drag-drop** - Elements can be freely reordered by index
3. **Row collapse** - Rows can hide subsequent panels until the next row
4. **Auto-migration** - Frontend automatically detects and migrates legacy format data

### Data Structure

**New Format (Grafana-style):**
```json
{
  "time": { "preset": "1h", "refreshInterval": 30 },
  "elements": [
    { "type": "row", "id": "row-1", "title": "Overview", "collapsed": false },
    { "type": "panel", "id": "panel-1", "data": { /* panel config */ } },
    { "type": "panel", "id": "panel-2", "data": { /* panel config */ } },
    { "type": "row", "id": "row-2", "title": "Details", "collapsed": true }
  ],
  "variables": []
}
```

**Legacy Format (deprecated):**
```json
{
  "time": { "preset": "1h", "refreshInterval": 30 },
  "panels": [
    { "id": "panel-1", "title": "...", "gridPos": { "x": 0, "y": 0, "w": 6, "h": 4 } }
  ],
  "rows": [
    { "id": "row-1", "title": "Overview", "gridY": 0, "panelIds": ["panel-1"] }
  ],
  "variables": []
}
```

## Migration Process

### Automatic Migration

The migration job runs automatically during Helm deployment using a `post-upgrade` hook:

```bash
# Deploy to OrbStack (runs migration automatically)
./scripts/deploy-orbstack.sh
```

The migration:
1. Identifies dashboards without `elements` field
2. Converts `panels[]` + `rows[]` → `elements[]`
3. Backs up legacy data as `_legacy_panels` and `_legacy_rows`
4. Updates dashboard content in-place

### Manual Migration

If needed, run the migration manually:

```bash
# Connect to database
kubectl exec -it -n orthic deploy/orthic-postgresql -- psql -U orthic orthic

# Run migration
\i /path/to/20260126_migrate_dashboard_to_elements.sql
```

## Rollback

If issues occur, roll back using the backup fields:

```bash
# Connect to database
kubectl exec -it -n orthic deploy/orthic-postgresql -- psql -U orthic orthic

# Run rollback script
\i /path/to/20260126_rollback_dashboard_to_legacy.sql
```

## Cleanup

After confirming migration is successful (recommended: wait 1 week), clean up backup fields:

```bash
# Connect to database
kubectl exec -it -n orthic deploy/orthic-postgresql -- psql -U orthic orthic

# Run cleanup script
\i /path/to/20260126_cleanup_dashboard_legacy_fields.sql
```

## Verification

### 1. Check Migration Job Status

```bash
# List migration jobs
kubectl get jobs -n orthic -l app.kubernetes.io/component=migration

# View job logs
kubectl logs -n orthic job/orthic-migrate-dashboard-elements-<timestamp>
```

### 2. Verify Database

```bash
# Connect to database
kubectl exec -it -n orthic deploy/orthic-postgresql -- psql -U orthic orthic

# Check dashboards have elements
SELECT
    id,
    title,
    jsonb_array_length(content->'elements') as elements_count,
    content ? '_legacy_panels' as has_backup
FROM custom_dashboards
LIMIT 10;
```

### 3. Test Frontend

1. Open dashboard: http://localhost:8081/metrics/custom
2. Create a new dashboard
3. Add rows and panels
4. Test drag-drop reordering
5. Save and reload - verify data persists

## Troubleshooting

### Migration Job Failed

```bash
# View job logs
kubectl logs -n orthic job/<job-name>

# Describe job
kubectl describe job -n orthic <job-name>

# Delete failed job and retry
kubectl delete job -n orthic <job-name>
helm upgrade orthic ./deploy/helm/orthic -n orthic
```

### Frontend Shows Empty Dashboard

1. Check browser console for errors
2. Verify API response format:
   ```bash
   curl -H "Authorization: Bearer $TOKEN" \
        http://localhost:8081/api/v1/dashboards/<id>
   ```
3. Check if `content.elements` exists in response

### Data Loss After Migration

1. Run rollback script (see Rollback section)
2. Report issue with:
   - Migration job logs
   - Dashboard ID
   - Expected vs actual data

## Benefits

- **Simpler drag-drop** - No Y-coordinate calculations
- **Grafana compatibility** - Same data structure as Grafana dashboards
- **Better UX** - Rows and panels at same hierarchy level
- **Easier import/export** - Direct Grafana JSON compatibility

## Breaking Changes

None - Frontend handles both formats transparently during transition period.

## Related Files

- Migration scripts: `crates/orthic-storage/migrations/20260126_*.sql`
- Kubernetes job: `deploy/helm/orthic/templates/migration-dashboard-elements.yaml`
- Frontend types: `apps/orthic-dashboard/src/types/customDashboard.ts`
- Store logic: `apps/orthic-dashboard/src/stores/dashboard.ts`
- Backend DTO: `crates/orthic-console/src/dto/dashboard.rs`
