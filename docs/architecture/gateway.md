# Orthic Gateway LLM Gateway

Orthic Gateway 是 Orthic 平台的 LLM API 网关组件，提供统一的模型调用入口，支持多种部署模式。

## 运行模式

Orthic Gateway 支持两种运行模式，通过环境变量 `ORTHIC_CONFIG_SOURCE` 切换：

| 模式 | 配置值 | 适用场景 | 依赖 |
|------|--------|----------|------|
| **Simple** | `env` (默认) | 开发测试、轻量级代理 | 仅环境变量 |
| **Enterprise** | `database` | 生产环境、完整功能 | PostgreSQL + Redis |

## Simple 模式

Simple 模式是轻量级代理模式，适合快速开发和测试。

### 特点

- **无状态**：不需要数据库，配置来自环境变量
- **零依赖**：仅需配置 Provider API Key
- **直接转发**：请求直接转发到 Provider，无认证/配额/计费
- **OpenAI 兼容**：支持 `/v1/chat/completions` 等标准接口

### 配置

```bash
# 必需
export OPENAI_API_KEY="sk-xxx"           # 或其他 Provider Key

# 可选
export ORTHIC_ADDR="0.0.0.0:8080"       # 监听地址
export RUST_LOG="info"                    # 日志级别
```

### 启动

```bash
./target/release/orthic-gateway
# 或
ORTHIC_CONFIG_SOURCE=env ./target/release/orthic-gateway
```

### 架构

```
Client Request
      │
      ▼
┌─────────────────┐
│  ProxyService   │  ← 轻量级请求处理
└────────┬────────┘
         │
         ▼
┌─────────────────┐
│ ProviderRegistry│  ← 从环境变量加载
└────────┬────────┘
         │
         ▼
    LLM Provider
```

### 使用示例

```bash
curl http://localhost:8080/v1/chat/completions \
  -H "Content-Type: application/json" \
  -H "Authorization: Bearer $OPENAI_API_KEY" \
  -d '{
    "model": "gpt-4o-mini",
    "messages": [{"role": "user", "content": "Hello"}]
  }'
```

## Enterprise 模式

Enterprise 模式提供完整的企业级功能，支持多租户、配额管理、计费等。

### 特点

- **完整认证**：API Key 验证、权限检查
- **配额管理**：RPM/TPM/日限额/月限额
- **计费系统**：Credits 扣费、BYOK 服务费
- **Fallback**：配额超限时自动切换备用 Endpoint
- **审计日志**：完整的请求记录

### 依赖

| 组件 | 用途 | 必需 |
|------|------|------|
| PostgreSQL | 数据存储（API Key、Endpoint、用量记录） | 是 |
| Redis | 配额计数器（RPM/TPM 等实时限制） | 是 |

### 配置

```bash
# 必需
export ORTHIC_CONFIG_SOURCE="database"
export DATABASE_URL="postgres://user:pass@localhost:5432/orthic"

# 可选（有默认值）
export REDIS_URL="redis://localhost:6379"
export ORTHIC_ADDR="0.0.0.0:8080"
export RUST_LOG="info"
```

### 启动

```bash
ORTHIC_CONFIG_SOURCE=database \
DATABASE_URL="postgres://localhost/orthic" \
./target/release/orthic-gateway
```

### 架构

```
Client Request
      │
      ▼
┌───────────────────────────────────────────────────────────────┐
│                      EnterpriseService                         │
│                                                                 │
│  ┌─────────────┐   ┌─────────────┐   ┌─────────────┐          │
│  │ API Key Auth│──▶│ Quota Check │──▶│ Credits     │          │
│  │ (Store)     │   │ (Redis)     │   │ Check       │          │
│  └─────────────┘   └─────────────┘   └─────────────┘          │
│         │                 │                 │                  │
│         └─────────────────┼─────────────────┘                  │
│                           ▼                                    │
│                  ┌─────────────────┐                           │
│                  │ ProviderRegistry│  ← 从数据库加载            │
│                  └────────┬────────┘                           │
│                           │                                    │
│         ┌─────────────────┼─────────────────┐                  │
│         ▼                 ▼                 ▼                  │
│  ┌───────────┐     ┌───────────┐     ┌───────────┐            │
│  │  Usage    │     │  Billing  │     │   Audit   │            │
│  │  Record   │     │  Process  │     │   Log     │            │
│  └───────────┘     └───────────┘     └───────────┘            │
└───────────────────────────────────────────────────────────────┘
         │
         ▼
    LLM Provider
```

### 请求处理流程

```
1. 提取 Authorization Header 中的 API Key
2. 验证 API Key（查询数据库，检查权限）
3. 解析 Endpoint（从 model 字段获取 ep_xxx）
4. 检查 RPM 配额（Redis 计数器）
5. 检查 Credits 余额（platform 模式）
6. 配额超限时尝试 Fallback Endpoint
7. 转发请求到 Provider
8. 记录用量、扣除 Credits
9. 返回响应（带自定义 Headers）
```

### 响应 Headers

| Header | 说明 |
|--------|------|
| X-Trace-Id | 分布式追踪 ID |
| X-Log-Id | 请求日志 ID |
| X-Endpoint-Id | 实际使用的 Endpoint |
| X-Provider-Id | 实际使用的 Provider |
| X-Fallback-From | Fallback 来源 Endpoint |
| X-Tokens-Used | 本次请求 Token 数 |
| X-Rate-Limit-Remaining | 剩余配额 |
| X-Credits-Remaining | 剩余 Credits |

## 部署模式

Enterprise 模式支持两种部署方式：

### SaaS 模式

平台托管，用户通过 Web 界面管理。

```yaml
# 环境配置
ORTHIC_MODE: saas
DATABASE_URL: postgres://...
REDIS_URL: redis://...
ORTHIC_MASTER_KEY: <加密密钥>

# 特点
- 平台预置 Provider（OpenAI、Anthropic 等）
- 用户可添加 BYOK Provider
- Credits 计费系统启用
- BYOK 服务费启用（超 100 万请求/月收 5%）
```

### 私有化部署

用户自行部署，完全自主管理。

```yaml
# 环境配置
ORTHIC_MODE: private
DATABASE_URL: postgres://...
REDIS_URL: redis://...
ORTHIC_MASTER_KEY: <加密密钥>

# 特点
- 无预置 Provider，用户自行添加
- Credits 系统可禁用
- 无 BYOK 服务费
- 完全自主管理配额
```

## 模式对比

| 功能 | Simple | Enterprise (SaaS) | Enterprise (私有化) |
|------|--------|-------------------|---------------------|
| 依赖 | 仅环境变量 | PostgreSQL + Redis | PostgreSQL + Redis |
| API Key 认证 | 直传 Provider | 自定义 sk-air-xxx | 自定义 sk-air-xxx |
| Endpoint 管理 | 无 | 完整 CRUD | 完整 CRUD |
| 配额限制 | 无 | RPM/TPM/日/月 | RPM/TPM/日/月 |
| Fallback | 无 | 支持 | 支持 |
| Credits 计费 | 无 | 支持 | 可选 |
| BYOK 服务费 | 无 | 5%（超免费额度） | 无 |
| 用量统计 | 无 | 完整 | 完整 |
| 审计日志 | 基础 | 完整 | 完整 |
| 多租户 | 无 | 支持 | 支持 |

## 核心概念

### Provider

代表一个 LLM 服务接入点：

```
┌─────────────────────────────────────────┐
│ Provider: prov_openai                   │
│ ├── Type: openai                        │
│ ├── Base URL: https://api.openai.com/v1 │
│ ├── Source: platform / byok             │
│ └── Models: gpt-4, gpt-4o, gpt-3.5-turbo│
└─────────────────────────────────────────┘
```

### Endpoint

代表一个可调用的模型入口：

```
┌─────────────────────────────────────────┐
│ Endpoint: ep_gpt4_algo                  │
│ ├── Model: gpt-4                        │
│ ├── Provider: prov_openai               │
│ ├── RPM Limit: 100                      │
│ ├── TPM Monthly: 5,000,000              │
│ └── Fallback: ep_gpt35_backup           │
└─────────────────────────────────────────┘
```

### API Key

代表访问凭证：

```
┌─────────────────────────────────────────┐
│ API Key: key_backend                    │
│ ├── Prefix: sk-air-xxxx                 │
│ ├── Owner: user-123                     │
│ ├── Allowed Endpoints: [ep_gpt4_algo]   │
│ └── RPM Override: 50                    │
└─────────────────────────────────────────┘
```

## 配额系统

配额检查是**叠加**的，两个维度都需要通过：

```
请求：API Key A → Endpoint X

检查 1：API Key 维度（隔离各 Key）
  - api_keys.rpm_limit
  - api_keys.tpm_limit

检查 2：Endpoint 维度（所有 Key 共享）
  - endpoints.rpm_limit
  - endpoints.tpm_limit
  - endpoints.tpm_limit_monthly

任一超限 → 尝试 Fallback → 返回 429
```

### 配额计数器（Redis）

```
# API Key 维度
quota:key:{api_key_id}:rpm:{minute}
quota:key:{api_key_id}:tpm:{minute}

# Endpoint 维度
quota:ep:{endpoint_id}:rpm:{minute}
quota:ep:{endpoint_id}:tpm:{minute}
quota:ep:{endpoint_id}:tpm_monthly:{month}
```

## 计费模式

### Platform 模式

用户使用平台提供的 Provider，按 Token 用量付费：

```
成本 = (input_tokens / 1M × input_price) + (output_tokens / 1M × output_price)
→ 从 Credits 余额扣除
```

### BYOK 模式

用户使用自己的 Provider API Key，平台收取服务费：

```
- 每月前 100 万请求：免费
- 超出部分：成本 × 5% 服务费
```

## 错误码

| HTTP | Code | 说明 |
|------|------|------|
| 401 | invalid_api_key | API Key 无效或已禁用 |
| 403 | endpoint_not_allowed | 无权访问该 Endpoint |
| 404 | endpoint_not_found | Endpoint 不存在 |
| 402 | insufficient_credits | Credits 余额不足 |
| 429 | rate_limit_exceeded | 超过配额限制 |
| 502 | provider_error | Provider 请求失败 |
| 503 | provider_unavailable | Provider 不可用 |
| 504 | timeout | 请求超时 |

## 快速开始

### 开发环境（Simple 模式）

```bash
# 1. 构建
cargo build --release

# 2. 配置
export OPENAI_API_KEY="sk-xxx"

# 3. 启动
./target/release/orthic-gateway

# 4. 测试
curl http://localhost:8080/health
```

### 生产环境（Enterprise 模式）

```bash
# 1. 准备依赖
docker run -d --name postgres -e POSTGRES_DB=orthic -p 5432:5432 postgres:16
docker run -d --name redis -p 6379:6379 redis:7

# 2. 配置
export ORTHIC_CONFIG_SOURCE=database
export DATABASE_URL="postgres://postgres@localhost:5432/orthic"
export REDIS_URL="redis://localhost:6379"

# 3. 运行迁移
# (需要先创建表结构)

# 4. 启动
./target/release/orthic-gateway

# 5. 测试
curl http://localhost:8080/health
```

## 管理 API

Enterprise 模式提供完整的 CRUD 管理 API，通过 `X-Owner-Id` Header 标识操作者。

### Provider API

```bash
# 列出 Provider（包括 platform 和自己的 BYOK）
GET /api/v1/providers

# 创建 BYOK Provider
POST /api/v1/providers
{
  "name": "My OpenAI",
  "provider_type": "openai",
  "api_key": "sk-xxx..."
}

# 获取/更新/删除
GET /api/v1/providers/{id}
PUT /api/v1/providers/{id}
DELETE /api/v1/providers/{id}
```

### Endpoint API

```bash
# 列出 Endpoint
GET /api/v1/endpoints

# 创建 Endpoint
POST /api/v1/endpoints
{
  "name": "GPT-4 Production",
  "model": "gpt-4",
  "provider_id": "prov_xxx",
  "rpm_limit": 100,
  "tpm_limit_monthly": 5000000
}

# 获取/更新/删除
GET /api/v1/endpoints/{id}
PUT /api/v1/endpoints/{id}
DELETE /api/v1/endpoints/{id}
```

### API Key API

```bash
# 列出 API Key
GET /api/v1/keys

# 创建 API Key（完整 key 仅返回一次）
POST /api/v1/keys
{
  "name": "Backend Service",
  "allowed_endpoint_ids": ["ep_xxx"],
  "rpm_limit": 50
}

# 获取/更新/删除
GET /api/v1/keys/{id}
PUT /api/v1/keys/{id}
DELETE /api/v1/keys/{id}
```

### 用量 & Credits

```bash
# 查询用量统计
GET /api/v1/usage?start=2024-01-01T00:00:00Z&end=2024-01-31T23:59:59Z&group_by=endpoint

# 查询 Credits 余额
GET /api/v1/credits
```

## 相关文档

- [API Key & Endpoint 管理设计](design/api-key-endpoint-management.md)
- [架构文档](ARCHITECTURE.md)
