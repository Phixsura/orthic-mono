# orthic-console 开发路线图

## 概述

orthic-console 是统一管理控制台后端服务，从 airlock-gateway 迁移管理 API，使 gateway 专注于高性能代理。

**目标**: 提供 API Key、Endpoint、Provider、用量统计、计费管理的完整 API。

---

## 里程碑规划

### M1: 项目初始化与基础架构 (Foundation)

**目标**: 建立项目骨架和核心基础设施

#### M1.1 项目结构搭建
- [ ] 创建 `crates/orthic-console` crate
- [ ] 配置 Cargo.toml 依赖
- [ ] 创建基础目录结构 (api/, service/, dto/, middleware/)
- [ ] 配置编译和测试

#### M1.2 配置管理
- [ ] 实现配置加载 (YAML + 环境变量)
- [ ] 服务器配置 (host, port)
- [ ] 数据库连接配置
- [ ] JWT 验证配置

#### M1.3 HTTP 服务基础
- [ ] Axum 路由框架搭建
- [ ] 健康检查端点 `/health`
- [ ] 统一错误处理 (OrthicError)
- [ ] 请求/响应日志中间件

#### M1.4 认证中间件
- [ ] JWT 验证中间件
- [ ] 用户上下文提取
- [ ] 组织上下文 (X-Org-Id)

**产出**: 可运行的空服务，健康检查和认证工作

---

### M2: API Key 管理 (Core Feature)

**目标**: 完整的 API Key CRUD 和轮换功能

#### M2.1 数据层
- [ ] 复用 orthic-storage 的 api_keys 表
- [ ] ApiKeyStore trait 和 PgApiKeyStore 实现
- [ ] 密钥生成和哈希存储

#### M2.2 服务层
- [ ] ApiKeyService 实现
- [ ] 创建 API Key (生成 sk-air-xxx)
- [ ] 列表查询 (分页、筛选)
- [ ] 更新 API Key
- [ ] 撤销 API Key
- [ ] 轮换 API Key

#### M2.3 API 层
- [ ] POST /api/keys - 创建
- [ ] GET /api/keys - 列表
- [ ] GET /api/keys/:id - 详情
- [ ] PATCH /api/keys/:id - 更新
- [ ] DELETE /api/keys/:id - 撤销
- [ ] POST /api/keys/:id/rotate - 轮换

#### M2.4 测试
- [ ] 单元测试 (service 层)
- [ ] 集成测试 (API 端到端)

**产出**: 完整的 API Key 管理功能

---

### M3: Endpoint 管理

**目标**: LLM 模型端点配置管理

#### M3.1 数据层
- [ ] 复用 orthic-storage 的 endpoints 表
- [ ] EndpointStore trait 和 PgEndpointStore 实现

#### M3.2 服务层
- [ ] EndpointService 实现
- [ ] 创建 Endpoint
- [ ] 列表查询
- [ ] 更新配置
- [ ] 删除 (检查关联)

#### M3.3 API 层
- [ ] POST /api/endpoints - 创建
- [ ] GET /api/endpoints - 列表
- [ ] GET /api/endpoints/:id - 详情
- [ ] PATCH /api/endpoints/:id - 更新
- [ ] DELETE /api/endpoints/:id - 删除

**产出**: 完整的 Endpoint 管理功能

---

### M4: Provider 管理

**目标**: LLM 提供商配置管理 (含 BYOK)

#### M4.1 数据层
- [ ] 复用 orthic-storage 的 providers 表
- [ ] ProviderStore trait 和 PgProviderStore 实现
- [ ] API Key 加密存储

#### M4.2 服务层
- [ ] ProviderService 实现
- [ ] 创建 Provider (BYOK)
- [ ] 列表查询 (platform/byok 筛选)
- [ ] 更新配置
- [ ] 删除 (检查关联 Endpoint)

#### M4.3 API 层
- [ ] POST /api/providers - 创建 BYOK
- [ ] GET /api/providers - 列表
- [ ] GET /api/providers/:id - 详情
- [ ] PATCH /api/providers/:id - 更新
- [ ] DELETE /api/providers/:id - 删除

**产出**: 完整的 Provider 管理功能

---

### M5: 用量统计

**目标**: API 使用量查询和分析

#### M5.1 数据层
- [ ] 复用 orthic-storage 的 usage_records 表
- [ ] UsageStore trait 和 PgUsageStore 实现
- [ ] 聚合查询优化

#### M5.2 服务层
- [ ] UsageService 实现
- [ ] 用量概览统计
- [ ] 按 Endpoint 统计
- [ ] 按 API Key 统计
- [ ] 实时用量查询

#### M5.3 API 层
- [ ] GET /api/usage - 用量概览
- [ ] GET /api/usage/by-endpoint - 按端点统计
- [ ] GET /api/usage/by-key - 按 Key 统计
- [ ] GET /api/usage/realtime - 实时用量

**产出**: 完整的用量统计功能

---

### M6: 计费管理

**目标**: 额度和账单管理

#### M6.1 数据层
- [ ] credits 表设计和实现
- [ ] invoices 表设计和实现
- [ ] transactions 表 (交易记录)

#### M6.2 服务层
- [ ] CreditService 实现
- [ ] 额度查询
- [ ] 充值处理
- [ ] InvoiceService 实现
- [ ] 账单生成
- [ ] 账单查询

#### M6.3 API 层
- [ ] GET /api/credits - 额度信息
- [ ] POST /api/credits/recharge - 充值
- [ ] GET /api/billing/invoices - 账单列表
- [ ] GET /api/billing/invoices/:id - 账单详情
- [ ] GET /api/billing/invoices/:id/pdf - 下载 PDF

#### M6.4 支付集成 (可选)
- [ ] Stripe 集成
- [ ] 支付回调处理

**产出**: 完整的计费管理功能

---

### M7: Webhook 管理

**目标**: 事件通知系统

#### M7.1 数据层
- [ ] webhooks 表设计和实现
- [ ] webhook_deliveries 表 (投递记录)

#### M7.2 服务层
- [ ] WebhookService 实现
- [ ] Webhook CRUD
- [ ] 事件分发
- [ ] 重试机制
- [ ] 签名生成

#### M7.3 API 层
- [ ] POST /api/webhooks - 创建
- [ ] GET /api/webhooks - 列表
- [ ] PATCH /api/webhooks/:id - 更新
- [ ] DELETE /api/webhooks/:id - 删除
- [ ] POST /api/webhooks/:id/test - 测试

**产出**: 完整的 Webhook 功能

---

### M8: Gateway 迁移与集成

**目标**: 从 airlock-gateway 迁移管理 API

#### M8.1 Gateway 代码迁移
- [ ] 迁移 api/ 模块代码到 console
- [ ] 移除 gateway 中的管理 API
- [ ] Gateway 改为只读模式

#### M8.2 数据共享验证
- [ ] 验证 console 和 gateway 共享数据库
- [ ] 测试配置更新后 gateway 生效

#### M8.3 文档更新
- [ ] 更新 gateway README
- [ ] 更新部署文档

**产出**: 职责分离完成，gateway 专注代理

---

### M9: 生产就绪

**目标**: 生产环境部署准备

#### M9.1 安全加固
- [ ] 速率限制实现
- [ ] CORS 配置
- [ ] 请求验证
- [ ] 敏感数据脱敏

#### M9.2 可观测性
- [ ] Prometheus metrics
- [ ] 结构化日志
- [ ] 分布式追踪 (OpenTelemetry)

#### M9.3 性能优化
- [ ] 数据库连接池调优
- [ ] 查询优化
- [ ] 缓存策略

#### M9.4 部署
- [ ] Docker 镜像
- [ ] Kubernetes 配置
- [ ] 健康检查和探针

**产出**: 生产就绪的服务

---

## 依赖关系

```
M1 (基础架构)
 │
 ├── M2 (API Key) ──┐
 │                  │
 ├── M3 (Endpoint) ─┼── M8 (Gateway 迁移)
 │                  │
 ├── M4 (Provider) ─┘
 │
 ├── M5 (用量统计)
 │
 ├── M6 (计费管理)
 │
 └── M7 (Webhook)
          │
          └── M9 (生产就绪)
```

---

## 技术栈

| 组件 | 技术选型 |
|------|----------|
| HTTP 框架 | Axum |
| 数据库 | PostgreSQL + sqlx |
| 序列化 | serde + serde_json |
| JWT | jsonwebtoken |
| 配置 | figment |
| 日志 | orthic-telemetry |
| 测试 | tokio-test |

---

## 开发原则

1. **复用优先**: 优先使用 orthic-storage、orthic-common 等现有 crate
2. **渐进迁移**: 从 gateway 逐步迁移，确保平滑过渡
3. **接口兼容**: API 保持与 gateway 现有管理 API 兼容
4. **测试驱动**: 每个功能都有对应的单元和集成测试

---

## 风险与对策

| 风险 | 对策 |
|------|------|
| 数据一致性 | 使用事务，共享数据库 |
| 迁移中断 | 灰度发布，双写过渡 |
| 性能瓶颈 | 预聚合统计，缓存热点数据 |
| 认证复杂 | 复用 orthic-user JWT，统一认证 |

---

## 进度跟踪

| 里程碑 | 状态 | 进度 | 详情 |
|--------|------|------|------|
| M1 基础架构 | ✅ 已完成 | 100% | [progress.m1.md](progress/progress.m1.md) |
| M2 API Key | ✅ 已完成 | 100% | [progress.m2.md](progress/progress.m2.md) |
| M3 Endpoint | ✅ 已完成 | 100% | [progress.m3.md](progress/progress.m3.md) |
| M4 Provider | ✅ 已完成 | 100% | [progress.m4.md](progress/progress.m4.md) |
| M5 用量统计 | ✅ 已完成 | 100% | [progress.m5.md](progress/progress.m5.md) |
| M6 计费管理 | ✅ 已完成 | 100% | [progress.m6.md](progress/progress.m6.md) |
| M7 Webhook | ✅ 已完成 | 100% | [progress.m7.md](progress/progress.m7.md) |
| M8 Gateway 迁移 | 待开始 | 0% | |
| M9 生产就绪 | 待开始 | 0% | |

---

## 版本规划

| 版本 | 包含里程碑 | 说明 |
|------|------------|------|
| v0.1.0 | M1-M4 | 核心 CRUD 功能 |
| v0.2.0 | M5-M7 | 统计和 Webhook |
| v0.3.0 | M8 | Gateway 迁移完成 |
| v1.0.0 | M9 | 生产就绪 |
