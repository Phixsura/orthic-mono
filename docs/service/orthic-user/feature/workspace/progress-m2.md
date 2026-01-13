# M2: Storage Layer - WorkspaceStore & RBAC

## Overview
Update store implementations to use new workspace_id/creator_id fields and create new WorkspaceStore.

## Status: Completed

## Tasks

### 2.1 Update store.rs
- [ ] Update `list_providers` to filter by `workspace_id` instead of `owner_id`
- [ ] Update `get_provider` SELECT to use `workspace_id, creator_id`
- [ ] Update `create_provider` INSERT to use `workspace_id, creator_id`
- [ ] Update `update_provider` RETURNING to use `workspace_id, creator_id`
- [ ] Update `list_endpoints` to filter by `workspace_id`
- [ ] Update `get_endpoint` SELECT to use `workspace_id, creator_id`
- [ ] Update `create_endpoint` INSERT to use `workspace_id, creator_id`
- [ ] Update endpoint update methods RETURNING clauses
- [ ] Update `list_api_keys` to filter by `workspace_id`
- [ ] Update `get_api_key_by_hash` SELECT to use `workspace_id, creator_id`
- [ ] Update `create_api_key` INSERT to use `workspace_id, creator_id`
- [ ] Update `update_api_key` RETURNING to use `workspace_id, creator_id`

### 2.2 Update organization.rs
- [ ] Update `list_organization_members` to include `role_id, invited_by, joined_at`
- [ ] Update `get_organization_member` to include `role_id, invited_by, joined_at`
- [ ] Update `add_organization_member` to use `role_id, invited_by`
- [ ] Update `update_member_role` to use `role_id`
- [ ] Update `get_user_role` to work with new RBAC model
- [ ] Update `list_team_members` to include `role` field
- [ ] Update `add_team_member` to support `role` field

### 2.3 Update webhook.rs
- [ ] Update `list_webhooks` to filter by `workspace_id`
- [ ] Update `get_webhook` SELECT to use `workspace_id, organization_id, creator_id`
- [ ] Update `create_webhook` INSERT to use `workspace_id, organization_id, creator_id`
- [ ] Update `update_webhook` RETURNING clause
- [ ] Update `find_by_event` SELECT clause

### 2.4 Update team_members model
- [ ] Add `role` field to `TeamMember` struct
- [ ] Add `role` field to `TeamMemberChangeset`

### 2.5 Create WorkspaceStore (New File)
- [ ] Create `crates/orthic-storage/src/workspace.rs`
- [ ] Implement `list_workspaces` for organization
- [ ] Implement `get_workspace` by id
- [ ] Implement `get_workspace_by_slug`
- [ ] Implement `create_workspace`
- [ ] Implement `update_workspace`
- [ ] Implement `delete_workspace` (soft delete)
- [ ] Implement `list_workspace_members`
- [ ] Implement `add_workspace_member`
- [ ] Implement `update_workspace_member_role`
- [ ] Implement `remove_workspace_member`
- [ ] Implement `get_user_workspaces`
- [ ] Export from `lib.rs`

### 2.6 Verify Compilation
- [ ] Run `cargo check -p orthic-storage`
- [ ] Fix any remaining compilation errors

## Files to Modify

| File | Changes |
|------|---------|
| `src/store.rs` | Replace owner_id/owner_type with workspace_id/creator_id in all SQL |
| `src/organization.rs` | Replace role with role_id, add invited_by/joined_at, update team_members |
| `src/webhook.rs` | Replace owner_id/owner_type with workspace_id/organization_id/creator_id |
| `src/models/shared/team_members.rs` | Add role field |
| `src/workspace.rs` | NEW - WorkspaceStore implementation |
| `src/lib.rs` | Export WorkspaceStore |

## Progress Log

| Date | Task | Status |
|------|------|--------|
| 2025-12-30 | Created M2 plan | Done |

## Notes

1. The `source` field in providers indicates platform vs user-created providers
2. For workspace-scoped queries, we may want to support both workspace_id filtering and fallback to platform resources
3. RBAC permission checking will be implemented as a separate module in a future milestone

