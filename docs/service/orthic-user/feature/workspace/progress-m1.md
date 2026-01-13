# M1: Database Schema & Migrations

## Overview
创建 Workspace 相关的数据库表结构和 Rust Model 文件。

## Status: Completed

## Tasks

### 1.1 Create workspaces.sql
- [x] Create `workspaces` table
- [x] Create `workspace_members` table
- [x] Add indexes

### 1.2 Update roles table (rbac.sql)
- [x] Simplify roles table - add `permissions` array field
- [x] Add `scope_type` field (organization/workspace)
- [x] Update seed data for built-in roles

### 1.3 Update organization_members
- [x] Change `role` VARCHAR to `role_id` reference

### 1.4 Update team_members
- [x] Add `role` field (team_admin, member)

### 1.5 Update resource tables (SQL schemas)
- [x] Add `workspace_id` to model_providers
- [x] Add `workspace_id` to endpoints
- [x] Add `workspace_id` to api_keys
- [x] Add `workspace_id` to pii_rules
- [x] Add `workspace_id` to webhooks
- [x] Add `workspace_id` to chat_logs
- [x] Add `creator_id` to all resource tables

### 1.6 Update Rust Models
- [x] Create `Workspace` and `WorkspaceChangeset` structs
- [x] Create `WorkspaceMember` and `WorkspaceMemberChangeset` structs
- [x] Update `Role` struct to include `scope_type` and `permissions`
- [x] Update `OrganizationMember` struct to use `role_id`
- [x] Update `Provider` struct to use `workspace_id` and `creator_id`
- [x] Update `Endpoint` struct to use `workspace_id` and `creator_id`
- [x] Update `ApiKey` struct to use `workspace_id` and `creator_id`
- [x] Update `PiiRule` struct to use `workspace_id` and `creator_id`
- [x] Update `Webhook` struct to use `workspace_id` and `creator_id`

## Files Changed

### SQL Schema Files
| File | Changes |
|------|---------|
| `schema/shared/workspaces.sql` | NEW - Workspace and WorkspaceMember tables |
| `schema/user/rbac.sql` | Rewritten - Simplified RBAC with permissions array |
| `schema/shared/org.sql` | Updated - organization_members uses role_id |
| `schema/shared/teams.sql` | Updated - team_members has role field |
| `schema/gateway/providers.sql` | Rewritten - workspace_id, creator_id instead of owner_id/owner_type |
| `schema/gateway/chat.sql` | Updated - Added workspace_id |
| `schema/gateway/pii.sql` | Updated - workspace_id, creator_id for custom rules |
| `schema/gateway/webhooks.sql` | Rewritten - workspace_id, creator_id instead of owner_id/owner_type |

### Rust Model Files
| File | Changes |
|------|---------|
| `models/shared/workspaces.rs` | NEW |
| `models/shared/workspace_members.rs` | NEW |
| `models/shared/mod.rs` | Updated - exports new modules |
| `models/shared/organization_members.rs` | Updated - role_id instead of role |
| `models/user/roles.rs` | Updated - scope_type, permissions fields |
| `models/gateway/model_providers.rs` | Updated - workspace_id, creator_id |
| `models/gateway/endpoints.rs` | Updated - workspace_id, creator_id |
| `models/gateway/api_keys.rs` | Updated - workspace_id, creator_id |
| `models/gateway/pii_rules.rs` | Updated - workspace_id, creator_id |
| `models/gateway/webhooks.rs` | Updated - workspace_id, creator_id |

## Progress Log

| Date | Task | Status |
|------|------|--------|
| 2025-01-30 | Created M1 plan | Done |
| 2025-12-30 | Created workspaces.sql | Done |
| 2025-12-30 | Updated rbac.sql | Done |
| 2025-12-30 | Updated org.sql, teams.sql | Done |
| 2025-12-30 | Updated providers.sql, chat.sql, pii.sql, webhooks.sql | Done |
| 2025-12-30 | Created/Updated all Rust model files | Done |

## Notes

1. SQL schema files define the new structure with workspace_id as the primary resource isolation unit
2. Rust model structs have been updated to match the new schema
3. **Store implementations** (store.rs, organization.rs, webhook.rs) still need to be updated in M2 to use new column names
4. Migration scripts (ALTER TABLE statements) will be created in M6 for existing data

## Next Steps
Proceed to M2: Update Store implementations to use new workspace_id/creator_id fields.
