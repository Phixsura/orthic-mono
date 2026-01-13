# Organization & Workspace Design

## Overview

本文档描述 Orthic 平台的多租户架构设计，包括组织(Organization)和工作区(Workspace)的层级关系、权限模型、用户流程以及 SSO 集成方案。

## 1. 核心概念

### 1.1 层级结构

```
┌─────────────────────────────────────────────────────────────────┐
│                      Orthic Platform                             │
├─────────────────────────────────────────────────────────────────┤
│                                                                  │
│  ┌───────────────────────────────────────────────────────────┐  │
│  │  Platform Organization (系统内置，ID: org_platform)        │  │
│  │  ├── 所有自注册用户自动加入                                  │  │
│  │  ├── 用户自动获得个人工作区 (personal, 私有)                 │  │
│  │  └── 用户可创建团队工作区 (team, 可邀请平台任意用户)         │  │
│  └───────────────────────────────────────────────────────────┘  │
│                                                                  │
│  ┌───────────────────────────────────────────────────────────┐  │
│  │  User-Created Organization (用户创建)                      │  │
│  │  ├── 独立计费单元                                           │  │
│  │  ├── 组织管理员管理成员                                      │  │
│  │  ├── 可绑定 SSO (SAML/OIDC)                                │  │
│  │  └── 工作区只能邀请组织成员                                  │  │
│  └───────────────────────────────────────────────────────────┘  │
│                                                                  │
│  ┌───────────────────────────────────────────────────────────┐  │
│  │  Enterprise Organization (私有化部署 / SSO 创建)           │  │
│  │  ├── SSO 登录自动创建/加入                                  │  │
│  │  ├── 完全数据隔离                                           │  │
│  │  └── 支持 SAML / OIDC / LDAP                               │  │
│  └───────────────────────────────────────────────────────────┘  │
│                                                                  │
└─────────────────────────────────────────────────────────────────┘
```

### 1.2 实体定义

#### Organization (组织)

| 字段 | 类型 | 说明 |
|------|------|------|
| id | VARCHAR(64) | 主键，格式: `org_{uuid}` |
| name | VARCHAR(255) | 显示名称 |
| slug | VARCHAR(64) | URL 友好标识，唯一 |
| owner_user_id | VARCHAR(64) | 创建者/所有者 |
| org_type | ENUM | `platform`, `team`, `enterprise` |
| billing_email | VARCHAR(255) | 计费联系邮箱 |
| settings | JSONB | 组织级配置 |
| sso_config_id | VARCHAR(64) | 关联的 SSO 配置 |
| created_at | TIMESTAMPTZ | 创建时间 |
| updated_at | TIMESTAMPTZ | 更新时间 |

**组织类型说明：**

- `platform`: 系统内置的默认组织，所有自注册用户归属于此
- `team`: 用户创建的团队组织，独立计费，可绑定 SSO
- `enterprise`: 企业组织，私有化部署或企业 SSO 登录时自动创建

#### Workspace (工作区)

| 字段 | 类型 | 说明 |
|------|------|------|
| id | VARCHAR(64) | 主键，格式: `ws_{uuid}` |
| organization_id | VARCHAR(64) | 所属组织 |
| name | VARCHAR(255) | 显示名称 |
| slug | VARCHAR(64) | 组织内唯一标识 |
| workspace_type | ENUM | `personal`, `team` |
| creator_id | VARCHAR(64) | 创建者 |
| is_default | BOOLEAN | 是否为用户默认工作区 |
| settings | JSONB | 工作区级配置 |
| created_at | TIMESTAMPTZ | 创建时间 |
| updated_at | TIMESTAMPTZ | 更新时间 |

**工作区类型说明：**

- `personal`: 个人工作区，私有，不允许邀请其他成员
- `team`: 团队工作区，可邀请成员协作

## 2. 权限模型

### 2.1 组织角色

| 角色 | 权限 |
|------|------|
| `owner` | 完全控制，可转让所有权，可删除组织 |
| `admin` | 管理成员、工作区、设置，不能删除组织 |
| `member` | 访问被分配的工作区 |
| `billing` | 查看和管理计费信息 |

### 2.2 工作区角色

| 角色 | 权限 |
|------|------|
| `owner` | 完全控制工作区，可删除 |
| `admin` | 管理工作区设置和成员 |
| `editor` | 编辑资源（API Keys, Providers, Routes） |
| `viewer` | 只读访问 |

### 2.3 权限矩阵

#### Platform Organization 内的工作区邀请规则

| 工作区类型 | 可邀请对象 | 需要确认 |
|------------|-----------|---------|
| personal | 不可邀请 | - |
| team | 平台任意用户（通过邮箱） | 是 |

#### User-Created Organization 内的工作区邀请规则

| 工作区类型 | 可邀请对象 | 需要确认 |
|------------|-----------|---------|
| personal | 不可邀请 | - |
| team | 仅组织成员 | 否（已是组织成员） |

## 3. 用户流程

### 3.1 SaaS 模式 - 用户注册

```
┌─────────┐     ┌─────────────┐     ┌─────────────────────┐
│  用户    │────▶│  注册页面    │────▶│  POST /auth/register │
└─────────┘     └─────────────┘     └──────────┬──────────┘
                                               │
                                               ▼
                                    ┌─────────────────────┐
                                    │  创建 User 记录      │
                                    └──────────┬──────────┘
                                               │
                                               ▼
                                    ┌─────────────────────┐
                                    │  加入 Platform Org   │
                                    │  (org_platform)     │
                                    └──────────┬──────────┘
                                               │
                                               ▼
                                    ┌─────────────────────┐
                                    │  创建 Personal       │
                                    │  Workspace          │
                                    └──────────┬──────────┘
                                               │
                                               ▼
                                    ┌─────────────────────┐
                                    │  返回 JWT Token      │
                                    │  (含 org_id,        │
                                    │   workspace_id)     │
                                    └─────────────────────┘
```

### 3.2 用户创建组织

```
┌─────────┐     ┌─────────────────────┐     ┌─────────────────────┐
│  用户    │────▶│  Settings > Orgs    │────▶│  POST /orgs          │
└─────────┘     └─────────────────────┘     └──────────┬──────────┘
                                                       │
                                                       ▼
                                            ┌─────────────────────┐
                                            │  创建 Organization   │
                                            │  (type: team)       │
                                            └──────────┬──────────┘
                                                       │
                                                       ▼
                                            ┌─────────────────────┐
                                            │  用户成为 owner      │
                                            └──────────┬──────────┘
                                                       │
                                                       ▼
                                            ┌─────────────────────┐
                                            │  创建 Personal       │
                                            │  Workspace (可选)    │
                                            └─────────────────────┘
```

### 3.3 工作区邀请流程

#### Platform Org 内邀请

```
邀请者: POST /workspaces/{ws_id}/invitations
        { "email": "colleague@example.com", "role": "editor" }
                            │
                            ▼
              ┌─────────────────────────────┐
              │  查找用户是否存在            │
              └──────────────┬──────────────┘
                             │
            ┌────────────────┴────────────────┐
            │                                 │
            ▼                                 ▼
    ┌───────────────┐               ┌───────────────────┐
    │  用户存在      │               │  用户不存在        │
    │  发送邀请通知   │               │  发送邀请邮件      │
    └───────┬───────┘               │  (含注册链接)      │
            │                       └─────────┬─────────┘
            ▼                                 │
    ┌───────────────┐                         ▼
    │  用户接受邀请   │               ┌───────────────────┐
    │  加入工作区    │               │  用户注册后        │
    └───────────────┘               │  自动加入工作区    │
                                    └───────────────────┘
```

### 3.4 用户切换工作区

```
┌─────────┐     ┌─────────────────────┐
│  用户    │────▶│  WorkspaceSwitcher  │
└─────────┘     └──────────┬──────────┘
                           │
                           ▼
                ┌─────────────────────┐
                │  GET /workspaces    │
                │  (列出用户所有工作区) │
                └──────────┬──────────┘
                           │
                           ▼
                ┌─────────────────────┐
                │  POST /auth/switch- │
                │  workspace          │
                │  { workspace_id }   │
                └──────────┬──────────┘
                           │
                           ▼
                ┌─────────────────────┐
                │  返回新 JWT Token    │
                │  (更新 workspace_id) │
                └─────────────────────┘
```

## 4. SSO 集成

### 4.1 支持的协议

| 协议 | 描述 | 典型使用场景 |
|------|------|-------------|
| SAML 2.0 | 企业标准，支持 Okta、Azure AD、OneLogin 等 | 大型企业 |
| OIDC | OpenID Connect，支持 Google、Auth0、Keycloak | 中小企业、SaaS |
| LDAP | 传统目录服务，支持 Active Directory | 内网私有化部署 |

### 4.2 SSO 配置存储

```sql
CREATE TABLE sso_configs (
    id VARCHAR(64) PRIMARY KEY DEFAULT gen_ulid(),
    organization_id VARCHAR(64) REFERENCES organizations(id),

    -- 协议类型
    provider_type VARCHAR(32) NOT NULL,  -- 'saml' | 'oidc' | 'ldap'
    enabled BOOLEAN NOT NULL DEFAULT FALSE,

    -- SAML 配置
    saml_metadata_url TEXT,
    saml_entity_id TEXT,
    saml_sso_url TEXT,
    saml_slo_url TEXT,
    saml_certificate TEXT,

    -- OIDC 配置
    oidc_discovery_url TEXT,
    oidc_client_id TEXT,
    oidc_client_secret_encrypted BYTEA,
    oidc_scopes TEXT[] DEFAULT ARRAY['openid', 'profile', 'email'],

    -- LDAP 配置
    ldap_url TEXT,
    ldap_base_dn TEXT,
    ldap_bind_dn TEXT,
    ldap_bind_password_encrypted BYTEA,
    ldap_user_filter TEXT DEFAULT '(uid={username})',
    ldap_group_filter TEXT,
    ldap_tls_enabled BOOLEAN DEFAULT TRUE,

    -- 用户配置
    auto_create_user BOOLEAN DEFAULT TRUE,
    auto_create_workspace BOOLEAN DEFAULT TRUE,
    default_role VARCHAR(64) DEFAULT 'member',

    -- 属性映射
    attribute_mapping JSONB DEFAULT '{
        "email": "email",
        "name": "displayName",
        "first_name": "givenName",
        "last_name": "sn",
        "groups": "memberOf"
    }'::jsonb,

    -- 元数据
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    created_by VARCHAR(64) NOT NULL,

    CONSTRAINT unique_org_sso UNIQUE (organization_id)
);
```

### 4.3 SSO 配置流程 (前端驱动)

```
┌─────────────────────────────────────────────────────────────────┐
│                    Settings > SSO Configuration                  │
├─────────────────────────────────────────────────────────────────┤
│                                                                  │
│  ┌─────────────────────────────────────────────────────────┐    │
│  │  Step 1: Choose Provider Type                            │    │
│  │                                                          │    │
│  │  ┌──────────┐  ┌──────────┐  ┌──────────┐              │    │
│  │  │  SAML    │  │  OIDC    │  │  LDAP    │              │    │
│  │  │  2.0     │  │          │  │          │              │    │
│  │  └──────────┘  └──────────┘  └──────────┘              │    │
│  └─────────────────────────────────────────────────────────┘    │
│                                                                  │
│  ┌─────────────────────────────────────────────────────────┐    │
│  │  Step 2: Import Configuration                            │    │
│  │                                                          │    │
│  │  [SAML] Metadata URL: ___________________________       │    │
│  │         [Import from URL]  or  [Upload XML]              │    │
│  │                                                          │    │
│  │  [OIDC] Discovery URL: ___________________________      │    │
│  │         [Auto-discover]                                  │    │
│  │         Client ID: ___________________________          │    │
│  │         Client Secret: ___________________________      │    │
│  │                                                          │    │
│  │  [LDAP] Server URL: ldaps://___________________________  │    │
│  │         Base DN: ___________________________            │    │
│  │         Bind DN: ___________________________            │    │
│  │         Bind Password: ___________________________      │    │
│  └─────────────────────────────────────────────────────────┘    │
│                                                                  │
│  ┌─────────────────────────────────────────────────────────┐    │
│  │  Step 3: Configure User Provisioning                     │    │
│  │                                                          │    │
│  │  [x] Auto-create users on first login                    │    │
│  │  [x] Auto-create personal workspace                      │    │
│  │  Default role: [member ▼]                                │    │
│  │                                                          │    │
│  │  Attribute Mapping:                                      │    │
│  │    Email    ←  email                                     │    │
│  │    Name     ←  displayName                               │    │
│  │    Groups   ←  memberOf                                  │    │
│  └─────────────────────────────────────────────────────────┘    │
│                                                                  │
│  ┌─────────────────────────────────────────────────────────┐    │
│  │  Step 4: Test & Enable                                   │    │
│  │                                                          │    │
│  │  [Test Connection]  [Save Draft]  [Enable SSO]          │    │
│  └─────────────────────────────────────────────────────────┘    │
│                                                                  │
└─────────────────────────────────────────────────────────────────┘
```

### 4.4 SSO 登录流程

#### SAML 登录

```
┌─────────┐     ┌─────────────┐     ┌─────────────┐     ┌─────────┐
│  用户    │────▶│  Login Page │────▶│  Orthic SP  │────▶│  IdP    │
└─────────┘     └─────────────┘     └──────┬──────┘     └────┬────┘
                                           │                  │
                                           │ AuthnRequest     │
                                           │─────────────────▶│
                                           │                  │
                                           │                  │ User Auth
                                           │                  │
                                           │  SAMLResponse    │
                                           │◀─────────────────│
                                           │                  │
                                    ┌──────┴──────┐          │
                                    │ Validate &   │          │
                                    │ Extract User │          │
                                    └──────┬──────┘          │
                                           │                  │
                              ┌────────────┴────────────┐    │
                              │                         │    │
                              ▼                         ▼    │
                      ┌─────────────┐         ┌─────────────┐
                      │ User Exists  │         │ Create User │
                      │ Login        │         │ (JIT)       │
                      └──────┬──────┘         └──────┬──────┘
                              │                       │
                              └───────────┬───────────┘
                                          │
                                          ▼
                              ┌─────────────────────┐
                              │  Issue JWT Token    │
                              │  (org_id, ws_id)    │
                              └─────────────────────┘
```

#### OIDC 登录

```
┌─────────┐     ┌─────────────┐     ┌─────────────┐     ┌─────────┐
│  用户    │────▶│  Login Page │────▶│  Orthic RP  │────▶│  OP     │
└─────────┘     └─────────────┘     └──────┬──────┘     └────┬────┘
                                           │                  │
                                           │ Authorization    │
                                           │ Request          │
                                           │─────────────────▶│
                                           │                  │
                                           │                  │ User Auth
                                           │                  │
                                           │  code callback   │
                                           │◀─────────────────│
                                           │                  │
                                    ┌──────┴──────┐          │
                                    │ Exchange     │          │
                                    │ code→tokens  │─────────▶│
                                    └──────┬──────┘          │
                                           │                  │
                                           │  userinfo        │
                                           │─────────────────▶│
                                           │◀─────────────────│
                                           │                  │
                              ┌────────────┴────────────┐    │
                              ▼                         ▼    │
                      ┌─────────────┐         ┌─────────────┐
                      │ User Exists  │         │ Create User │
                      └──────┬──────┘         └──────┬──────┘
                              │                       │
                              └───────────┬───────────┘
                                          │
                                          ▼
                              ┌─────────────────────┐
                              │  Issue JWT Token    │
                              └─────────────────────┘
```

## 5. 数据库 Schema 变更

### 5.1 新增字段

```sql
-- workspaces 表新增 workspace_type 字段
ALTER TABLE workspaces
ADD COLUMN workspace_type VARCHAR(32) NOT NULL DEFAULT 'team';

-- 添加约束
ALTER TABLE workspaces
ADD CONSTRAINT chk_workspace_type
CHECK (workspace_type IN ('personal', 'team'));

-- organizations 表新增 org_type 字段 (如果不存在)
ALTER TABLE organizations
ADD COLUMN IF NOT EXISTS org_type VARCHAR(32) NOT NULL DEFAULT 'team';

ALTER TABLE organizations
ADD CONSTRAINT chk_org_type
CHECK (org_type IN ('platform', 'team', 'enterprise'));
```

### 5.2 初始化 Platform Organization

```sql
-- 创建平台默认组织 (迁移脚本)
INSERT INTO organizations (id, name, slug, owner_user_id, org_type)
VALUES (
    'org_platform',
    'Orthic Platform',
    'platform',
    'system',
    'platform'
) ON CONFLICT (id) DO NOTHING;
```

### 5.3 工作区邀请表

```sql
CREATE TABLE workspace_invitations (
    id VARCHAR(64) PRIMARY KEY DEFAULT gen_ulid(),
    workspace_id VARCHAR(64) NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    email VARCHAR(255) NOT NULL,
    role VARCHAR(32) NOT NULL DEFAULT 'viewer',
    token VARCHAR(255) NOT NULL UNIQUE,
    invited_by VARCHAR(64) NOT NULL REFERENCES users(id),
    expires_at TIMESTAMPTZ NOT NULL,
    accepted_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    CONSTRAINT chk_invitation_role CHECK (role IN ('admin', 'editor', 'viewer'))
);

CREATE INDEX idx_workspace_invitations_email ON workspace_invitations(email);
CREATE INDEX idx_workspace_invitations_token ON workspace_invitations(token);
```

## 6. API 设计

### 6.1 Organization APIs

```yaml
# 列出用户所属的组织
GET /api/user/orgs
Response:
  - id: org_platform
    name: Orthic Platform
    org_type: platform
    role: member
  - id: org_abc123
    name: My Team
    org_type: team
    role: owner

# 创建组织
POST /api/user/orgs
Request:
  name: My Team
  slug: my-team  # optional, auto-generated if not provided
Response:
  id: org_abc123
  name: My Team
  slug: my-team
  org_type: team

# 获取组织详情
GET /api/user/orgs/{org_id}

# 更新组织
PATCH /api/user/orgs/{org_id}
Request:
  name: New Name
  billing_email: billing@example.com

# 删除组织 (仅 owner)
DELETE /api/user/orgs/{org_id}

# 邀请成员加入组织
POST /api/user/orgs/{org_id}/invitations
Request:
  email: user@example.com
  role: member

# 列出组织成员
GET /api/user/orgs/{org_id}/members
```

### 6.2 Workspace APIs

```yaml
# 列出用户可访问的工作区
GET /api/user/workspaces
Query:
  org_id: org_abc123  # optional filter
Response:
  - id: ws_personal_123
    name: My Personal Space
    workspace_type: personal
    organization_id: org_platform
    is_default: true
  - id: ws_team_456
    name: Team Project
    workspace_type: team
    organization_id: org_platform

# 创建工作区
POST /api/user/workspaces
Request:
  name: Team Project
  organization_id: org_platform
  workspace_type: team  # 'personal' not allowed via API
Response:
  id: ws_team_456
  name: Team Project
  workspace_type: team

# 切换当前工作区 (获取新 Token)
POST /api/user/auth/switch-workspace
Request:
  workspace_id: ws_team_456
Response:
  access_token: eyJ...
  refresh_token: eyJ...
  workspace:
    id: ws_team_456
    name: Team Project

# 邀请成员加入工作区
POST /api/user/workspaces/{ws_id}/invitations
Request:
  email: colleague@example.com
  role: editor

# 接受邀请
POST /api/user/workspaces/invitations/{token}/accept

# 列出工作区成员
GET /api/user/workspaces/{ws_id}/members
```

### 6.3 SSO Admin APIs

```yaml
# 获取 SSO 配置
GET /api/user/orgs/{org_id}/sso

# 导入 SAML 配置 (从 metadata URL)
POST /api/user/orgs/{org_id}/sso/saml/import
Request:
  metadata_url: https://idp.example.com/metadata.xml
Response:
  entity_id: https://idp.example.com
  sso_url: https://idp.example.com/sso
  certificate: "-----BEGIN CERTIFICATE-----..."

# 导入 OIDC 配置 (自动发现)
POST /api/user/orgs/{org_id}/sso/oidc/discover
Request:
  discovery_url: https://accounts.google.com/.well-known/openid-configuration
Response:
  authorization_endpoint: https://accounts.google.com/o/oauth2/v2/auth
  token_endpoint: https://oauth2.googleapis.com/token
  userinfo_endpoint: https://openidconnect.googleapis.com/v1/userinfo

# 保存 SSO 配置
PUT /api/user/orgs/{org_id}/sso
Request:
  provider_type: saml
  saml_metadata_url: https://...
  saml_entity_id: https://...
  auto_create_user: true
  default_role: member
  attribute_mapping:
    email: email
    name: displayName

# 测试 SSO 连接
POST /api/user/orgs/{org_id}/sso/test

# 启用/禁用 SSO
POST /api/user/orgs/{org_id}/sso/enable
POST /api/user/orgs/{org_id}/sso/disable
```

## 7. JWT Token 结构

```json
{
  "sub": "usr_abc123",
  "iss": "orthic-user",
  "aud": "orthic",
  "exp": 1704067200,
  "iat": 1704063600,
  "nbf": 1704063600,
  "jti": "jti_unique_id",

  "email": "user@example.com",
  "name": "John Doe",

  "org_id": "org_platform",
  "org_type": "platform",
  "org_role": "member",

  "workspace_id": "ws_personal_123",
  "workspace_type": "personal",
  "workspace_role": "owner",

  "permissions": ["read", "write"],

  "sid": "ses_session_id"
}
```

## 8. 前端组件

### 8.1 WorkspaceSwitcher

位置: Header 右侧

```tsx
<WorkspaceSwitcher>
  <CurrentWorkspace>
    <Avatar />
    <Name>My Personal Space</Name>
    <ChevronDown />
  </CurrentWorkspace>

  <Dropdown>
    <Section title="Platform">
      <WorkspaceItem active>My Personal Space (Personal)</WorkspaceItem>
      <WorkspaceItem>Team Project</WorkspaceItem>
    </Section>

    <Section title="My Team">
      <WorkspaceItem>Development</WorkspaceItem>
      <WorkspaceItem>Production</WorkspaceItem>
    </Section>

    <Divider />
    <CreateWorkspaceButton />
    <ManageOrgsButton />
  </Dropdown>
</WorkspaceSwitcher>
```

### 8.2 CreateWorkspaceDialog

```tsx
<Dialog>
  <Title>Create Workspace</Title>

  <Form>
    <Field label="Organization">
      <Select>
        <Option>Orthic Platform (default)</Option>
        <Option>My Team</Option>
      </Select>
    </Field>

    <Field label="Name">
      <Input placeholder="e.g., Production, Development" />
    </Field>

    <Field label="Type">
      <RadioGroup>
        <Radio value="team">Team Workspace (can invite members)</Radio>
      </RadioGroup>
      <Note>Personal workspaces are private and created automatically.</Note>
    </Field>
  </Form>

  <Actions>
    <Button variant="secondary">Cancel</Button>
    <Button variant="primary">Create</Button>
  </Actions>
</Dialog>
```

## 9. 实现阶段

### Phase 1: 基础架构 (P0)

- [ ] 数据库 Schema 变更 (workspace_type, org_type)
- [ ] 创建 Platform Organization
- [ ] 修改注册流程，自动创建个人工作区
- [ ] JWT Token 包含 org_id 和 workspace_id
- [ ] 登录时默认选择个人工作区

### Phase 2: 工作区管理 (P0)

- [ ] Workspace CRUD APIs
- [ ] Switch Workspace API (刷新 Token)
- [ ] 前端 WorkspaceSwitcher 组件
- [ ] 前端 CreateWorkspaceDialog

### Phase 3: 组织管理 (P1)

- [ ] Organization CRUD APIs
- [ ] 组织成员管理
- [ ] 前端组织设置页面
- [ ] 组织邀请流程

### Phase 4: 工作区协作 (P1)

- [ ] Workspace Invitation APIs
- [ ] 邀请邮件发送
- [ ] 邀请接受流程
- [ ] 工作区成员管理

### Phase 5: SSO 后端 (P2)

- [ ] SSO Config 存储
- [ ] SAML Metadata 解析
- [ ] OIDC Discovery 支持
- [ ] SSO 登录端点

### Phase 6: SSO 前端 (P2)

- [ ] SSO 配置页面
- [ ] 一键导入功能
- [ ] 连接测试
- [ ] 属性映射配置

### Phase 7: LDAP 支持 (P3)

- [ ] LDAP 连接管理
- [ ] LDAP 认证
- [ ] 组映射

## 10. 安全考虑

1. **数据隔离**: 不同组织的数据严格隔离，查询必须包含 org_id 过滤
2. **权限检查**: 所有 API 必须验证用户对资源的访问权限
3. **SSO 安全**:
   - SAML 签名验证
   - OIDC state 参数防 CSRF
   - 敏感配置加密存储
4. **邀请安全**:
   - Token 一次性使用
   - 设置过期时间
   - 限制发送频率

## 11. 参考

- [SAML 2.0 Specification](https://docs.oasis-open.org/security/saml/v2.0/)
- [OpenID Connect Core 1.0](https://openid.net/specs/openid-connect-core-1_0.html)
- [RFC 4511 - LDAP](https://tools.ietf.org/html/rfc4511)
