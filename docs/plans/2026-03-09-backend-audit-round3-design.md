# Backend Audit Round 3: Query Safety, Config Validation, API Contract

## Problem

Audit found 6 P1, 8 P2, 7 P3 issues across SQL query safety, configuration handling, and API contract alignment.

## Findings Summary

**P1:** 9 unbounded queries (no LIMIT), 3 API endpoint mismatches (activate/promote, PATCH/PUT, missing promql), gateway config lacks validate(), sidecar key not checked at boot.

**P2:** 2 unbounded ANY() batches, localhost defaults in prod code, no config bounds checking, dual sidecar env naming, empty DB URL default, inconsistent env prefixes, 4 dead synthetic API methods, 3+ potential missing indexes.

**P3:** Magic numbers undocumented, sidecar TOML required, gateway validation in main.rs not config.rs, unused backend routes.

---

## Phase 1: SQL Query Safety

### 1.1 Add LIMIT to 9 unbounded queries

All list queries in `store.rs` and `webhook.rs` need a reasonable LIMIT. Use 500 as default max for workspace-scoped queries, 100 for global queries.

**Files:** `crates/orthic-storage/src/store.rs`, `crates/orthic-storage/src/webhook.rs`

- `list_routes()` — add `LIMIT 500`
- `list_routes_with_config()` — add `LIMIT 500`
- `list_api_keys()` — add `LIMIT 500`
- `list_synthetic_scenarios()` — add `LIMIT 100`
- `list_enabled_synthetic_configs()` — add `LIMIT 100`
- `list_running_synthetic_configs()` — add `LIMIT 100`
- `list_dashboard_projects()` — add `LIMIT 500`
- `list_dashboards()` — add `LIMIT 500`
- `list_webhooks()` — add `LIMIT 500`

### 1.2 Add batch size validation

**Files:** `crates/orthic-storage/src/store.rs`

- `get_providers_by_ids()` — reject if ids.len() > 500
- `batch_update_provider_models_enabled()` — reject if model_ids.len() > 500

---

## Phase 2: API Contract Fixes

### 2.1 Fix activate → promote

Frontend calls `/activate`, backend has `/promote`. Fix frontend to match backend.

**File:** `apps/orthic-dashboard/src/api/console.ts:274`

### 2.2 Fix PATCH → PUT for synthetic config

Frontend uses PATCH, backend expects PUT.

**File:** `apps/orthic-dashboard/src/api/synthetic.ts:128`

### 2.3 Handle missing /metrics/promql

Check if backend has handler. If not, remove frontend dead code or add route.

### 2.4 Remove unused synthetic API methods

Remove `getConfig()`, `enable()`, `disable()`, `update()` if not called from any component.

---

## Phase 3: Gateway Config Validation

### 3.1 Add Config::validate()

Follow console pattern. Validate: port > 0, host non-empty, database.url non-empty, pool bounds, timeout bounds, sample_rate 0.0-1.0.

**File:** `crates/orthic-gateway/src/config.rs`

### 3.2 Sidecar encryption key validation

Validate at startup that encryption key is set when key_source="env".

**File:** `crates/decryption-sidecar/src/config.rs`

---

## Phase 4: Config Hardening

### 4.1 Config bounds checking

Add validation for all numeric config fields: timeouts > 0, pool sizes > 0, sample_rate in [0.0, 1.0].

### 4.2 Standardize sidecar env vars

Remove legacy `SIDECAR_*` env var support, keep only `ORTHIC_SIDECAR__*`.

### 4.3 Remove localhost defaults

Replace hardcoded localhost defaults with empty/None and validate at startup.

### 4.4 Clean up dead synthetic API methods

---

## Phase 5: P3 Items

### 5.1 Document magic numbers
### 5.2 Move gateway validation from main.rs to config layer
### 5.3 Make sidecar TOML optional

---

## Success Criteria

- `cargo clippy --workspace` passes
- `cargo test --workspace` passes
- `npx tsc --noEmit` passes (frontend)
- Zero unbounded queries in non-test code
- Gateway config validates at load time
- Frontend API calls match backend routes
