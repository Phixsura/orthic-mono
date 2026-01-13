# Milestone 2: Registration Flow + Personal Workspace

## 目标

1. 修改注册流程，自动将用户加入 Platform Organization
2. 注册时自动创建个人工作区 (personal workspace)
3. 用户成为个人工作区的 owner

## 任务清单

- [ ] 2.1 分析当前注册代码
- [ ] 2.2 修改注册流程加入 Platform Organization
- [ ] 2.3 注册时自动创建个人工作区
- [ ] 2.4 创建 organization_members 记录
- [ ] 2.5 创建 workspace_members 记录
- [ ] 2.6 验证编译通过
- [ ] 2.7 测试注册流程

## 进度记录

### 2026-01-01

**开始时间**: 开始 M2 开发

---

## 设计要点

### 注册流程变更

```
用户注册
    ↓
创建 User 记录
    ↓
查找 Platform Organization (org_type = 'platform')
    ↓
创建 organization_members 记录 (user_id, org_id, role='member')
    ↓
创建 Workspace 记录 (workspace_type = 'personal', name = "{user.display_name}'s Workspace")
    ↓
创建 workspace_members 记录 (user_id, workspace_id, role='owner')
    ↓
返回用户信息 + 默认 workspace_id
```

### 关键代码位置

- 注册 handler: `crates/orthic-user/src/auth/handlers.rs`
- 用户存储: `crates/orthic-user/src/store/postgres.rs`
- 模型定义: `crates/orthic-storage/src/models/`

---

## 详细变更

### 2.1 注册 Handler 变更

文件: `crates/orthic-user/src/auth/handlers.rs`

需要在用户创建后：
1. 查找 Platform Organization
2. 添加用户到 organization_members
3. 创建个人 workspace
4. 添加用户到 workspace_members

### 2.2 Store 层变更

可能需要添加以下方法：
- `find_platform_organization()` - 查找 Platform Org
- `add_organization_member()` - 添加组织成员
- `create_workspace()` - 创建工作区
- `add_workspace_member()` - 添加工作区成员

---

## 验证步骤

1. `cargo build --package orthic-user`
2. 启动服务，调用注册 API
3. 检查数据库：
   - users 表有新用户
   - organization_members 有记录
   - workspaces 有个人工作区
   - workspace_members 有 owner 记录
