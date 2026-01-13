# Milestone 1: Database Schema & Platform Organization

## 目标

1. 更新数据库 Schema，添加必要的字段和表
2. 初始化 Platform Organization
3. 创建 SSO 配置表和工作区邀请表

## 任务清单

- [x] 1.1 修改 `workspaces` 表，添加 `workspace_type` 字段
- [x] 1.2 修改 `organizations` 表，确保有 `org_type` 字段
- [x] 1.3 创建 `sso_configs` 表
- [x] 1.4 创建 `workspace_invitations` 表
- [x] 1.5 创建迁移脚本初始化 Platform Organization
- [x] 1.6 更新 Rust 实体模型
- [x] 1.7 验证编译通过

## 进度记录

### 2026-01-01

**开始时间**: 开始 M1 开发

**完成时间**: M1 全部完成

#### 完成内容

1. **Schema 更新**
   - `workspaces.sql`: 添加 `workspace_type` 字段 (personal/team)
   - `org.sql`: 确认 `org_type` 字段支持 platform/team/enterprise
   - `sso_configs.sql`: 完整 SSO 配置表 (SAML/OIDC/LDAP)
   - `workspace_invitations.sql`: 工作区邀请表

2. **Rust 实体模型**
   - `workspaces.rs`: 添加 `workspace_type` 到 Changeset
   - `sso_configs.rs`: 新建完整 SsoConfig 和 SsoConfigChangeset
   - `workspace_invitations.rs`: 新建 WorkspaceInvitation 和 Changeset
   - `mod.rs`: 更新模块导出

3. **编译验证**
   - `cargo build --package orthic-storage` ✓
   - `cargo build --package orthic-user` ✓
   - `RUSTFLAGS="-Dwarnings" cargo check` ✓

---

## 详细变更

### 1.1 workspaces 表变更

文件: `crates/orthic-storage/schema/shared/workspaces.sql`

```sql
-- 添加 workspace_type 字段
ALTER TABLE workspaces
ADD COLUMN workspace_type VARCHAR(32) NOT NULL DEFAULT 'team';

-- 约束: personal 或 team
ALTER TABLE workspaces
ADD CONSTRAINT chk_workspace_type CHECK (workspace_type IN ('personal', 'team'));
```

### 1.2 organizations 表变更

文件: `crates/orthic-storage/schema/shared/org.sql`

确保 `org_type` 字段存在并支持 `platform`, `team`, `enterprise`。

### 1.3 sso_configs 表

新文件: `crates/orthic-storage/schema/shared/sso_configs.sql`

### 1.4 workspace_invitations 表

新文件: `crates/orthic-storage/schema/shared/workspace_invitations.sql`

### 1.5 Platform Organization 初始化

迁移脚本: `crates/orthic-storage/migrations/0003_platform_org.sql`

---

## 验证步骤

1. `cargo build --package orthic-storage`
2. `cargo build --package orthic-user`
3. 检查迁移脚本语法
