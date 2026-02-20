---
id: index
title: 可观测性
sidebar_label: 概览
slug: /features/observability
---

# 可观测性

> **一目了然地了解你的 LLM 使用情况**

Orthic Gateway 提供企业级可观测性能力，让你对 AI 应用的每一次调用都心中有数。无论是调试问题、优化成本，还是确保合规，Orthic 都能为你提供清晰的洞察。

---

## 为什么可观测性很重要？

使用 LLM 构建应用时，你可能会遇到这些问题：

- **"这个请求为什么这么慢？"** — 需要追踪每个环节的耗时
- **"这个月花了多少钱？"** — 需要精确到每个用户、每个模型的成本
- **"哪个用户在滥用 API？"** — 需要快速定位异常行为
- **"出错时我怎么排查？"** — 需要完整的请求上下文

Orthic 的可观测性系统帮你回答所有这些问题。

---

## 核心能力

### 📊 实时指标

监控 AI 应用的关键健康指标：

| 你关心的问题 | Orthic 提供的答案 |
|------------|------------------|
| API 响应快不快？ | P50/P95/P99 延迟分位数 |
| 服务稳定吗？ | 成功率、错误率趋势 |
| 花了多少钱？ | 实时成本、按维度拆分 |
| 用了多少 Token？ | 输入/输出 Token 统计 |
| 哪个模型用得多？ | 按 Provider/Model 分布 |

👉 [查看指标详情](./metrics.md)

---

### 📝 请求日志

记录每一次 LLM 调用的完整信息：

```
谁 → 什么时候 → 调用了什么 → 花了多少钱 → 结果如何
```

**关键特性：**
- ✅ 完整请求/响应内容（可选）
- ✅ 自定义元数据标签
- ✅ PII 自动脱敏
- ✅ 多种存储后端
- ✅ 灵活的保留策略

👉 [查看日志详情](./logging.md)

---

### 🔍 分布式追踪

追踪请求在系统中的完整路径：

```
你的应用 → Orthic Gateway → 认证 → 安全检查 → Provider → 响应
   │                          │         │          │
   └─ 5ms ─────────────────► 10ms ───► 50ms ────► 800ms
```

**关键特性：**
- ✅ OpenTelemetry 标准
- ✅ GenAI 语义约定
- ✅ W3C Trace Context
- ✅ 与日志自动关联

👉 [查看追踪详情](./tracing.md)

---

### 💰 预算控制

设置花费上限，避免账单惊喜：

| 限制类型 | 场景 |
|---------|------|
| 日预算 | 防止单日异常消耗 |
| 月预算 | 控制整体支出 |
| 告警阈值 | 提前预警（如 80%） |
| 超限动作 | 阻止请求 or 仅告警 |

👉 [查看预算详情](./budget.md)

---

## 快速开始

### 30 秒体验可观测性

**1. 发送一个带元数据的请求：**

```bash
curl http://your-gateway/v1/chat/completions \
  -H "Authorization: Bearer sk-orth-xxx" \
  -H "X-Orthic-Meta-env: production" \
  -H "X-Orthic-Meta-feature: chat-bot" \
  -H "X-Orthic-User: user_12345" \
  -d '{
    "model": "gpt-4o",
    "messages": [{"role": "user", "content": "Hello!"}]
  }'
```

**2. 在 Dashboard 中查看：**

- 打开 **Logs** 页面
- 筛选 `env=production`
- 看到刚才的请求，包含完整元数据

**3. 查看实时指标：**

- 打开 **Overview** 页面
- 观察 QPS、延迟、成本曲线

---

## 自定义元数据

给每个请求打上你的业务标签，方便后续分析：

### 使用方式

通过 HTTP Header 传递：

| Header | 用途 | 示例 |
|--------|------|------|
| `X-Orthic-Meta-{key}` | 自定义字段 | `X-Orthic-Meta-env: prod` |
| `X-Orthic-User` | 用户归因 | `X-Orthic-User: user_123` |

### 常见场景

```bash
# 场景 1: 区分环境
-H "X-Orthic-Meta-env: production"

# 场景 2: 追踪功能模块
-H "X-Orthic-Meta-feature: customer-support"

# 场景 3: 关联业务 ID
-H "X-Orthic-Meta-order-id: ORD-12345"

# 场景 4: 用户归因
-H "X-Orthic-User: user_abc123"
```

### 在 Dashboard 中筛选

1. 进入 **Logs** 页面
2. 使用筛选器：
   - **User**: 按用户筛选
   - **Metadata**: 按自定义字段筛选
3. 查看聚合分析

### 限制

| 限制 | 值 | 说明 |
|------|-----|------|
| 最大 Key 数 | 16 | 防止滥用 |
| Key 最大长度 | 64 字符 | 简洁的命名 |
| Value 最大长度 | 256 字符 | 避免过大 |
| 允许字符 | `a-z`, `0-9`, `-`, `_` | Key 只能用这些字符 |

---

## 可观测性架构

```
┌─────────────────────────────────────────────────────────────────┐
│                        你的应用                                  │
└───────────────────────────┬─────────────────────────────────────┘
                            │ HTTP Request
                            │ + X-Orthic-Meta-* headers
                            │ + traceparent header
                            ▼
┌─────────────────────────────────────────────────────────────────┐
│                    Orthic Gateway                                │
│  ┌─────────────────────────────────────────────────────────┐    │
│  │                    Pipeline                              │    │
│  │  Auth → Guardrails → Quota → Budget → Forward → Billing │    │
│  └─────────────────────────────────────────────────────────┘    │
│                            │                                     │
│           ┌────────────────┼────────────────┐                   │
│           ▼                ▼                ▼                   │
│    ┌──────────┐     ┌──────────┐     ┌──────────┐              │
│    │  Metrics │     │   Logs   │     │  Traces  │              │
│    │Prometheus│     │PostgreSQL│     │   OTLP   │              │
│    └────┬─────┘     └────┬─────┘     └────┬─────┘              │
└─────────┼────────────────┼────────────────┼─────────────────────┘
          ▼                ▼                ▼
    ┌──────────┐     ┌──────────┐     ┌──────────┐
    │ Grafana  │     │Dashboard │     │  Jaeger  │
    └──────────┘     └──────────┘     └──────────┘
```

---

## 与其他工具集成

### Grafana

导入预置 Dashboard，一键获得专业监控视图：

```bash
# 下载 Dashboard
curl -O https://github.com/anthropics/orthic/releases/download/latest/grafana-dashboards.zip
```

包含面板：
- Overview（总览）
- Costs（成本分析）
- Latency（延迟分析）
- Errors（错误分析）

### Jaeger / Tempo

查看分布式追踪：

```yaml
# config.yaml
tracing:
  otlp:
    endpoint: http://jaeger:4317
```

### 日志聚合

支持导出到：
- Elasticsearch
- Loki
- ClickHouse

---

## 常见问题

### Q: 可观测性会影响性能吗？

A: 影响极小。指标收集是异步的，日志使用带缓冲的异步写入，追踪支持采样。在高负载测试中，可观测性开销 < 1ms。

### Q: 元数据会被记录到日志吗？

A: 是的。所有 `X-Orthic-Meta-*` header 会被记录到 `chat_logs.metadata` 字段（JSONB 格式），方便后续查询和分析。

### Q: 如何保护敏感数据？

A:
1. 日志内容支持 PII 自动脱敏
2. 可以配置不记录请求/响应内容
3. 元数据中不要放敏感信息

### Q: 追踪采样率设多少合适？

A:
- 开发环境: 100%（全量采样）
- 生产环境: 10%（节省存储）
- 错误请求: 始终采样

---

## 下一步

| 功能 | 描述 | 链接 |
|------|------|------|
| **📊 指标系统** | 42+ 个业务指标，Prometheus 集成 | [查看指标](./metrics.md) |
| **📝 审计日志** | 记录每一次 LLM 调用的完整信息 | [查看日志](./logging.md) |
| **🔍 分布式追踪** | 追踪请求在系统中的完整路径 | [查看追踪](./tracing.md) |
| **💰 预算控制** | 设置日/月花费上限，避免账单惊喜 | [查看预算](./budget.md) |
