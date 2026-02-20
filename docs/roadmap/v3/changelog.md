# Orthic Gateway v3 Changelog

> 开发变更日志，按时间倒序

---

## 2024-12-22

### feat(pipeline): enable true parallel execution with interior mutability

**变更内容：**
- Handler trait 从 `&mut Ctx` 改为 `&Ctx`
- PipelineContext 使用内部可变性模式 (OnceLock, Atomic*, DashMap)
- Step/Phase 使用 `futures::join_all` 实现真正并行执行

**影响文件：**
- `orthic-pipeline/src/handler.rs`
- `orthic-pipeline/src/step.rs`
- `orthic-pipeline/src/phase.rs`
- `orthic-gateway/src/pipeline/dag/context.rs`
- 所有 handler 文件

**性能提升：**
- Pipeline 阶段可真正并行执行
- 减少不必要的等待时间

---

### feat(config): add HTTP connection pool configuration

**变更内容：**
- 新增 HTTP 连接池配置项
- `pool_idle_timeout`: 空闲连接超时 (默认 90s)
- `pool_max_idle_per_host`: 每主机最大空闲连接 (默认 32)

**配置示例：**
```yaml
http:
  pool_idle_timeout: 90
  pool_max_idle_per_host: 32
```

**影响文件：**
- `orthic-config/src/lib.rs`
- `orthic-gateway/src/forwarder.rs`
- `orthic-gateway/src/gateway.rs`

---

### test(gateway): add integration tests, benchmarks, and load tests

**新增内容：**

1. **集成测试** (`crates/orthic-core/tests/`)
   - `chat_flow_test.rs`: 完整聊天流程测试
   - `trace_id_test.rs`: LogId 测试
   - `common/mod.rs`: 测试工具

2. **基准测试** (`crates/orthic-core/benches/`)
   - `health_endpoint.rs`: Criterion 基准测试

3. **负载测试** (`tests/load/`)
   - `health.js`: k6 健康检查测试
   - `chat.js`: k6 聊天端点测试

**测试覆盖：**
- 非流式/流式聊天
- 错误处理 (400, 401, 429, 502)
- 并发请求
- LogId 唯一性

---

### docs: add testing guide and design documentation

**新增文档：**
- `docs/guides/testing.md`: 测试指南
- `docs/design/connection-pool.md`: 连接池设计
- `docs/design/load-balancing.md`: 负载均衡设计

**更新文档：**
- `CONTRIBUTING.md`: 添加测试章节
- `docs/guides/README.md`: 添加测试指南链接

---

## 2024-12-21

### feat(telemetry): add OpenTelemetry distributed tracing support

- 集成 OpenTelemetry SDK
- 支持 OTLP exporter
- 请求链路追踪

### feat(telemetry): complete metrics integration across gateway

- Prometheus 指标暴露
- 请求计数、延迟直方图
- 配额使用指标

---

## 2024-12-20

### refactor(config): migrate from TOML to YAML format

- 配置格式从 TOML 迁移到 YAML
- 支持环境变量覆盖
- 添加配置验证

---

## Earlier Changes

### feat(gateway): integrate encryption service into gateway

- Provider API Key 加密存储
- AES-256-GCM 加密
- 密钥轮换支持

### feat(storage): add CachedStore for config lookups

- Redis 缓存层
- 配置热加载
- TTL 管理

### feat(quota): implement token bucket rate limiting

- Token Bucket 算法
- RPM/TPM/RPD/TPD 限制
- Redis 分布式计数

### feat(audit): add audit logging framework

- 审计事件定义
- 异步写入
- 多输出支持 (stdout, file, database)

### feat(filter): add PII and injection detection

- PII 检测 (Email, Phone)
- Prompt Injection 检测
- 敏感词过滤

### feat(auth): add API key authentication

- API Key 验证
- 租户解析
- RBAC 基础

### feat(providers): add multi-provider support

- OpenAI 兼容适配器
- Anthropic 原生支持
- 故障转移

### feat(core): implement proxy service with hooks

- Hook 扩展点
- 请求/响应处理
- 流式支持

---

## 里程碑

| 日期 | 里程碑 |
|------|--------|
| 2024-12-22 | 并行执行优化、测试框架完成 |
| 2024-12-21 | 可观测性集成 (Prometheus + OTel) |
| 2024-12-20 | YAML 配置迁移 |
| 2024-12-15 | DAG Pipeline 架构 |
| 2024-12-10 | 企业模式基础 (PostgreSQL + Redis) |
| 2024-12-01 | orthic-core 基础架构 |

---

*持续更新中...*
