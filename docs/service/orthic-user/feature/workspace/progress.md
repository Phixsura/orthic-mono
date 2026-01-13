# Workspace Feature - Multi-tenancy Architecture (Option C)

## Overview

实现 Team + Workspace 并存的多租户架构：
- **Organization**: 租户边界，计费单位
- **Team**: 行政管理（部门），可选
- **Workspace**: 资源隔离单元，业务/项目边界

## Architecture

```
Organization (org_xxx)
├── Teams (可选，行政管理)
│   └── team_members
│
└── Workspaces (资源隔离)
    ├── workspace_members (独立于 Team，可跨团队)
    ├── Providers (creator_id)
    ├── Endpoints (creator_id)
    ├── API Keys (creator_id)
    ├── PII Rules (creator_id)
    ├── Webhooks (creator_id)
    └── Chat Logs
```

## Milestones

| Milestone | Description | Status | Progress Doc |
|-----------|-------------|--------|--------------|
| M1 | Database Schema & Rust Models | **Completed** | [progress-m1.md](./progress-m1.md) |
| M2 | Storage Layer - WorkspaceStore & RBAC | **Completed** | [progress-m2.md](./progress-m2.md) |
| M3 | Update Resource Tables (providers, endpoints, api_keys) | Not Started | [progress-m3.md](./progress-m3.md) |
| M4 | Console API Refactor | Not Started | [progress-m4.md](./progress-m4.md) |
| M5 | Gateway Integration | Not Started | [progress-m5.md](./progress-m5.md) |
| M6 | Data Migration & Cleanup | Not Started | [progress-m6.md](./progress-m6.md) |

## Key Design Decisions

### 1. RBAC (Simplified)
- 保留 `roles` 表，权限直接存储在 `permissions` 数组字段
- 内置角色：org_owner, org_admin, org_member, ws_owner, ws_admin, ws_member, ws_viewer
- 支持组织自定义角色

### 2. Resource Ownership
- 所有资源增加 `workspace_id` 和 `creator_id`
- 移除 `owner_id` / `owner_type` 模式
- 资源冗余存储 `organization_id` 便于查询

### 3. Permission Hierarchy
```
Organization Level:
├── org_owner  → 所有权限
├── org_admin  → 管理所有工作区
└── org_member → 需要在工作区单独授权

Workspace Level:
├── ws_owner   → 工作区完全控制
├── ws_admin   → 管理资源和成员
├── ws_member  → 使用资源，管理自己的 API Key
└── ws_viewer  → 只读
```

## Files Changed (M1 Complete)

### New Files
- `crates/orthic-storage/schema/shared/workspaces.sql`
- `crates/orthic-storage/src/models/shared/workspaces.rs`
- `crates/orthic-storage/src/models/shared/workspace_members.rs`

### Modified Files
- `crates/orthic-storage/schema/shared/org.sql` - organization_members.role_id
- `crates/orthic-storage/schema/shared/teams.sql` - team_members.role
- `crates/orthic-storage/schema/gateway/providers.sql` - workspace_id, creator_id
- `crates/orthic-storage/schema/gateway/chat.sql` - workspace_id
- `crates/orthic-storage/schema/gateway/pii.sql` - workspace_id, creator_id
- `crates/orthic-storage/schema/gateway/webhooks.sql` - workspace_id, creator_id
- `crates/orthic-storage/schema/user/rbac.sql` - permissions array, scope_type
- All corresponding Rust model files

## Pending Work (M2)

### Files to Update
- `crates/orthic-storage/src/store.rs` - Update SQL queries to use workspace_id/creator_id
- `crates/orthic-storage/src/organization.rs` - Update to use role_id
- `crates/orthic-storage/src/webhook.rs` - Update to use workspace_id/creator_id

### Files to Create
- `crates/orthic-storage/src/workspace.rs` - WorkspaceStore
- `crates/orthic-storage/src/rbac/mod.rs` - RBAC module
- `crates/orthic-storage/src/rbac/permissions.rs` - Permission definitions
- `crates/orthic-storage/src/rbac/checker.rs` - Permission checker

## Current Status

- [x] Design document completed
- [x] M1: Database Schema & Rust Models
- [ ] M2: Storage Layer (In Progress)
- [ ] M3: Resource Tables
- [ ] M4: Console API
- [ ] M5: Gateway Integration
- [ ] M6: Migration & Cleanup

## Last Updated
2025-12-30
