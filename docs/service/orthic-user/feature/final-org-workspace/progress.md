# Organization & Workspace Feature - Development Progress

## Overview

本文档记录组织与工作区功能的开发进度。

## Milestones

| Milestone | 描述 | 状态 |
|-----------|------|------|
| M1 | 数据库 Schema + Platform Org 初始化 | **已完成** |
| M2 | 注册流程 + 个人工作区自动创建 | **已完成** |
| M3 | JWT Token 更新 (org_id, workspace_id) | **已完成** |
| M4 | Workspace CRUD API | **已完成** |
| M5 | Organization CRUD API | **已完成** |
| M6 | 工作区切换 API | **已完成** (merged into M4) |
| M7 | 工作区邀请系统 | **已完成** |
| M8 | SSO 配置存储 | **已完成** |
| M9 | 前端 WorkspaceSwitcher | **已完成** |

## Current Status

**当前里程碑**: M9 已完成，所有里程碑完成

**最后更新**: 2026-01-02

---

## Daily Log

### 2026-01-01

- [x] 创建设计文档 `design.md`
- [x] 规划里程碑
- [x] M1: 数据库 Schema 变更
  - [x] 添加 `workspace_type` 字段到 workspaces 表
  - [x] 添加 `org_type` 字段到 organizations 表
  - [x] 创建 `sso_configs` 表
  - [x] 创建 `workspace_invitations` 表
  - [x] 初始化 Platform Organization
  - [x] 更新 Rust 实体模型
  - [x] 验证编译通过 (orthic-storage, orthic-user)
- [x] M2: 注册流程 + 个人工作区自动创建
  - [x] 添加 workspace_store 到 Services 结构体
  - [x] 更新 AppState 包含 workspace_store
  - [x] 添加 get_platform_organization 到 OrganizationStore trait
  - [x] 实现注册流程自动加入 Platform Org + 创建 Personal Workspace
  - [x] 更新 generate_token_pair 支持 workspace_id
  - [x] 修复测试编译 (middleware.rs, mock implementations)
  - [x] 验证所有测试通过 (16 passed)
- [x] M3: JWT Token 更新 (org_id, workspace_id)
  - [x] 确认 Claims 结构已包含 org_id, workspace_id 字段
  - [x] 确认 generate_token_pair 已支持所有字段
  - [x] 确认中间件正确提取 Claims
- [x] M4: Workspace CRUD API (包含 M6 工作区切换)
  - [x] 创建 workspaces.rs HTTP 处理器
  - [x] 实现 GET /workspaces - 列出用户的工作区
  - [x] 实现 GET /workspaces/:id - 获取工作区详情
  - [x] 实现 POST /workspaces - 创建工作区
  - [x] 实现 PUT /workspaces/:id - 更新工作区
  - [x] 实现 DELETE /workspaces/:id - 删除工作区
  - [x] 实现 GET /workspaces/:id/members - 列出工作区成员
  - [x] 实现 POST /workspaces/:id/members - 添加工作区成员
  - [x] 实现 DELETE /workspaces/:id/members/:user_id - 移除成员
  - [x] 实现 PUT /workspaces/:id/members/:user_id/role - 更新成员角色
  - [x] 实现 POST /workspaces/switch - 切换工作区
  - [x] 添加路由到 mod.rs 和 build_router
  - [x] 修复 ApiError 构造模式 (使用 ErrorCode)
  - [x] 验证编译通过 (cargo check)
  - [x] 验证所有测试通过 (16 passed)

### 2026-01-02

- [x] M5: Organization CRUD API (已完成 - 之前已实现)
  - [x] 确认 organizations.rs 已包含完整实现:
    - POST / - 创建组织
    - GET / - 列出用户的组织
    - GET /:org_id - 获取组织详情
    - PUT /:org_id - 更新组织
    - DELETE /:org_id - 删除组织
    - GET /:org_id/members - 列出组织成员
    - POST /:org_id/members - 添加组织成员
    - DELETE /:org_id/members/:user_id - 移除成员
    - PUT /:org_id/members/:user_id/role - 更新成员角色
    - POST /:org_id/invitations - 创建邀请
    - GET /:org_id/invitations - 列出邀请
    - DELETE /:org_id/invitations/:code - 撤销邀请
    - POST /invitations/:code/accept - 接受邀请
    - POST /switch - 切换组织
  - [x] 验证编译通过 (cargo check)
  - [x] 验证所有测试通过 (16 passed)

- [x] M7: 工作区邀请系统 (已完成 - 之前已实现)
  - [x] 确认 WorkspaceInvitation 实体和数据库表已存在
  - [x] 确认工作区邀请 CRUD 已集成到 workspaces.rs
  - [x] 验证邀请创建、列出、接受、撤销功能

- [x] M8: SSO 配置存储
  - [x] 确认 sso_configs 表已在 migrations 中创建
  - [x] 添加 `Sso` 前缀到 IdPrefix 枚举
  - [x] 创建 SsoConfigStore 实现 (sso_config.rs)
    - create / get / update / delete
    - list_by_organization
    - set_primary / clear_primary
  - [x] 创建 SSO HTTP 端点 (sso.rs)
    - GET /organizations/:org_id/sso - 列出 SSO 配置
    - POST /organizations/:org_id/sso - 创建 SSO 配置
    - GET /organizations/:org_id/sso/:sso_id - 获取详情
    - PUT /organizations/:org_id/sso/:sso_id - 更新配置
    - DELETE /organizations/:org_id/sso/:sso_id - 删除配置
    - PUT /organizations/:org_id/sso/:sso_id/saml - 更新 SAML 配置
    - PUT /organizations/:org_id/sso/:sso_id/oidc - 更新 OIDC 配置
    - PUT /organizations/:org_id/sso/:sso_id/ldap - 更新 LDAP 配置
    - POST /organizations/:org_id/sso/:sso_id/enable - 启用
    - POST /organizations/:org_id/sso/:sso_id/disable - 禁用
    - POST /organizations/:org_id/sso/:sso_id/primary - 设为主要
  - [x] 集成到 build_router (嵌套在 /organizations/:org_id/sso)
  - [x] 验证编译通过 (cargo check --package orthic-user)
  - [x] 验证所有测试通过 (16 passed)

- [x] M9: 前端 WorkspaceSwitcher
  - [x] 探索前端代码结构 (React + TypeScript + Zustand + React Query)
  - [x] 在 `@/api/auth.ts` 添加 Workspace 类型和 API:
    - `Workspace` interface
    - `SwitchWorkspaceResponse` interface
    - `getWorkspaces()` - 获取用户工作区列表
    - `switchWorkspace(workspaceId)` - 切换工作区
  - [x] 扩展 `@/stores/auth.ts` auth store:
    - 添加 `workspaces` 和 `currentWorkspace` 状态
    - 添加 `setWorkspaces`, `setCurrentWorkspace`, `switchWorkspace` actions
    - 更新 `initialize()` 在 app 加载时获取工作区
    - 更新 `logout()` 清除工作区状态
  - [x] 创建 `WorkspaceSwitcher.tsx` 组件:
    - 工作区选择器下拉菜单
    - 按工作区类型显示不同图标 (personal/team/project)
    - 支持异步切换工作区
    - 显示加载状态
  - [x] 集成到 `Sidebar.tsx`:
    - 在 Organization Selector 下方添加 WorkspaceSwitcher
  - [x] 验证 TypeScript 编译通过 (pnpm exec tsc --noEmit)
