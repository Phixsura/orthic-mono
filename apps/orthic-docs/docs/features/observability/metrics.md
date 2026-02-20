# 指标系统

> **实时了解你的 LLM 应用健康状况**

指标是你了解 AI 应用运行状态的仪表盘。想知道 API 响应快不快？成功率高不高？花了多少钱？Orthic 提供 42+ 个业务指标，让这些问题都有答案。

:::tip 核心能力
- **42+ 指标** — 覆盖请求、Token、成本、错误等维度
- **8 种标签** — 多维度切片分析
- **双导出** — 同时支持 Prometheus 和 OTLP
- **实时监控** — 秒级指标更新
- **预置 Dashboard** — 开箱即用的 Grafana 面板
:::

---

## 指标能帮你做什么？

| 你的问题 | 指标能告诉你 |
|----------|-------------|
| **API 响应快不快？** | P50/P95/P99 延迟分位数，首 Token 时间 |
| **服务稳定吗？** | 成功率、错误率趋势，各类错误分布 |
| **花了多少钱？** | 实时成本，按 Provider/Model/Route 拆分 |
| **用了多少 Token？** | 输入/输出 Token 统计，Token/请求平均值 |
| **哪个模型用得多？** | 按 Provider/Model 的请求分布 |
| **有没有异常？** | 限流次数、配额使用率、预算消耗 |

---

## 快速开始

### 30 秒查看指标

**1. 访问 Prometheus 端点：**

```bash
curl http://your-gateway:9090/metrics
```

**2. 在 Grafana 中添加数据源：**

- 打开 Grafana → Configuration → Data Sources
- 选择 Prometheus
- 输入 `http://prometheus:9090`
- 点击 Save & Test

**3. 导入预置 Dashboard：**

- 打开 Grafana → Dashboards → Import
- 输入 Dashboard ID 或上传 JSON
- 选择数据源，点击 Import

---

## 完整指标列表（42 个）

Orthic Gateway 提供 **42 个** Prometheus 指标，按功能分类如下：

---

### 📊 核心请求指标（5 个）

| 指标名 | 类型 | 说明 |
|--------|------|------|
| `orthic_gateway_requests_total` | Counter | 总请求数 |
| `orthic_gateway_request_duration_seconds` | Histogram | 请求延迟（端到端） |
| `orthic_gateway_tokens_total` | Counter | Token 总数（含输入输出） |
| `orthic_gateway_cost_micro_cents_total` | Counter | 总成本（微美分） |
| `orthic_gateway_time_to_first_token_seconds` | Histogram | 首 Token 时间（TTFT） |

**常见查询：**

```promql
# QPS（每秒请求数）
rate(orthic_gateway_requests_total[5m])

# P99 延迟
histogram_quantile(0.99, rate(orthic_gateway_request_duration_seconds_bucket[5m]))

# 首 Token 时间 P95（流式请求）
histogram_quantile(0.95, rate(orthic_gateway_time_to_first_token_seconds_bucket[5m]))

# 过去 24 小时成本（转换为美元）
increase(orthic_gateway_cost_micro_cents_total[24h]) / 1000000
```

---

### 🔑 API Key 指标（4 个）

按 API Key 维度统计使用情况：

| 指标名 | 类型 | 说明 |
|--------|------|------|
| `orthic_gateway_api_key_requests_total` | Counter | 按 Key 的请求数 |
| `orthic_gateway_api_key_tokens_total` | Counter | 按 Key 的 Token 数 |
| `orthic_gateway_api_key_cost_micro_cents_total` | Counter | 按 Key 的成本 |
| `orthic_gateway_api_key_quota_remaining_gauge` | Gauge | Key 的配额剩余 |

---

### 🔌 Provider 指标（4 个）

监控 LLM Provider 状态：

| 指标名 | 类型 | 说明 |
|--------|------|------|
| `orthic_gateway_provider_requests_total` | Counter | Provider 请求数 |
| `orthic_gateway_provider_duration_seconds` | Histogram | Provider 响应时间 |
| `orthic_gateway_provider_up_gauge` | Gauge | Provider 可用性（0/1） |
| `orthic_gateway_provider_rate_limit_remaining_gauge` | Gauge | Provider 速率限制剩余 |

**常见查询：**

```promql
# Provider 可用性
orthic_gateway_provider_up_gauge

# Provider 延迟 P95
histogram_quantile(0.95, rate(orthic_gateway_provider_duration_seconds_bucket[5m]))
```

---

### 📈 配额指标（4 个）

监控配额使用情况：

| 指标名 | 类型 | 说明 |
|--------|------|------|
| `orthic_gateway_quota_remaining_gauge` | Gauge | 配额剩余量 |
| `orthic_gateway_quota_limit_gauge` | Gauge | 配额限制值 |
| `orthic_gateway_quota_exceeded_total` | Counter | 配额超限次数 |
| `orthic_gateway_api_key_quota_remaining_gauge` | Gauge | API Key 配额剩余 |

**常见查询：**

```promql
# 配额使用率
1 - (orthic_gateway_quota_remaining_gauge / orthic_gateway_quota_limit_gauge)

# 配额即将耗尽（< 10%）
orthic_gateway_quota_remaining_gauge / orthic_gateway_quota_limit_gauge < 0.1
```

---

### 💰 预算指标（3 个）

监控预算使用情况：

| 指标名 | 类型 | 说明 |
|--------|------|------|
| `orthic_gateway_budget_used_micro_cents_gauge` | Gauge | 已用预算（微美分） |
| `orthic_gateway_budget_limit_micro_cents_gauge` | Gauge | 预算限额（微美分） |
| `orthic_gateway_budget_alert_triggered_total` | Counter | 预算告警触发次数 |

**常见查询：**

```promql
# 预算使用率
orthic_gateway_budget_used_micro_cents_gauge / orthic_gateway_budget_limit_micro_cents_gauge
```

---

### 🔄 连接与并发指标（5 个）

监控系统负载：

| 指标名 | 类型 | 说明 |
|--------|------|------|
| `orthic_gateway_active_requests_gauge` | Gauge | 当前处理中的请求数 |
| `orthic_gateway_active_connections_gauge` | Gauge | 当前活跃连接数 |
| `orthic_gateway_concurrency_current_gauge` | Gauge | 当前并发请求数 |
| `orthic_gateway_concurrency_queue_size_gauge` | Gauge | 并发队列大小 |
| `orthic_gateway_concurrency_queue_timeout_total` | Counter | 队列超时次数 |

---

### 🔀 路由与降级指标（6 个）

监控路由决策和降级情况：

| 指标名 | 类型 | 说明 |
|--------|------|------|
| `orthic_gateway_fallbacks_total` | Counter | 降级使用次数 |
| `orthic_gateway_retries_total` | Counter | 重试次数 |
| `orthic_gateway_route_matches_total` | Counter | 路由匹配次数 |
| `orthic_gateway_routing_decisions_total` | Counter | 路由决策次数 |
| `orthic_gateway_semantic_routing_matches_total` | Counter | 语义路由匹配次数 |
| `orthic_gateway_smart_routing_score_gauge` | Gauge | 智能路由评分 |

---

### 💾 缓存指标（4 个）

监控语义缓存效果：

| 指标名 | 类型 | 说明 |
|--------|------|------|
| `orthic_gateway_cache_operations_total` | Counter | 缓存操作次数（hit/miss） |
| `orthic_gateway_cache_tokens_saved_total` | Counter | 缓存节省的 Token 数 |
| `orthic_gateway_cache_cost_saved_micro_cents_total` | Counter | 缓存节省的成本 |
| `orthic_gateway_cache_similarity_histogram` | Histogram | 缓存相似度分布 |

**常见查询：**

```promql
# 缓存命中率
sum(rate(orthic_gateway_cache_operations_total{result="hit"}[5m]))
/
sum(rate(orthic_gateway_cache_operations_total[5m]))

# 缓存节省的成本（美元/小时）
rate(orthic_gateway_cache_cost_saved_micro_cents_total[1h]) / 1000000
```

---

### 🛡️ 安全与 Guardrails 指标（3 个）

监控安全检查：

| 指标名 | 类型 | 说明 |
|--------|------|------|
| `orthic_gateway_security_checks_total` | Counter | 安全检查次数 |
| `orthic_gateway_guardrails_total` | Counter | Guardrails 检查次数 |
| `orthic_gateway_guardrails_duration_seconds` | Histogram | Guardrails 检查耗时 |

---

### 📝 Prompt 与 Transform 指标（4 个）

监控 Prompt 注入和消息转换：

| 指标名 | 类型 | 说明 |
|--------|------|------|
| `orthic_gateway_prompt_operations_total` | Counter | Prompt 操作次数 |
| `orthic_gateway_prompt_tokens_injected_total` | Counter | 注入的 Token 数 |
| `orthic_gateway_transform_operations_total` | Counter | 消息转换次数 |
| `orthic_gateway_message_truncation_total` | Counter | 消息截断次数 |

---

### 📋 日志指标（2 个）

监控审计日志：

| 指标名 | 类型 | 说明 |
|--------|------|------|
| `orthic_gateway_logging_sampled_total` | Counter | 日志采样次数 |
| `orthic_gateway_logging_redacted_total` | Counter | 日志脱敏次数 |

---

## 常用 PromQL 查询

### 成功率与错误率

```promql
# 成功率
sum(rate(orthic_gateway_requests_total{status="success"}[5m]))
/
sum(rate(orthic_gateway_requests_total[5m]))

# 按 Provider 错误率
sum by (provider) (rate(orthic_gateway_requests_total{status="error"}[5m]))
/
sum by (provider) (rate(orthic_gateway_requests_total[5m]))
```

### 成本分析

```promql
# 按 Provider 统计成本（美元/天）
sum by (provider) (increase(orthic_gateway_cost_micro_cents_total[24h])) / 1000000

# 按 Route 统计成本
sum by (route_id) (increase(orthic_gateway_cost_micro_cents_total[24h])) / 1000000

# 按 API Key 统计成本
sum by (api_key_id) (increase(orthic_gateway_api_key_cost_micro_cents_total[24h])) / 1000000
```

### Token 分析

```promql
# Token 消耗速率（每分钟）
rate(orthic_gateway_tokens_total[1m]) * 60

# 每请求平均 Token
rate(orthic_gateway_tokens_total[5m]) / rate(orthic_gateway_requests_total[5m])
```

### 配额与预算

```promql
# 配额使用率
1 - (orthic_gateway_quota_remaining_gauge / orthic_gateway_quota_limit_gauge)

# 配额即将耗尽（< 10%）
orthic_gateway_quota_remaining_gauge / orthic_gateway_quota_limit_gauge < 0.1

# 预算使用率
orthic_gateway_budget_used_micro_cents_gauge / orthic_gateway_budget_limit_micro_cents_gauge
```

---

## 标签维度

所有指标支持以下标签，可用于多维度切片分析：

| 标签 | 说明 | 示例值 |
|------|------|--------|
| `provider` | Provider 名称 | `openai`, `anthropic`, `azure` |
| `model` | 模型名称 | `gpt-4o`, `claude-3-opus`, `gpt-4o-mini` |
| `route_id` | Route ID | `route_prod_chat`, `route_dev` |
| `api_key_id` | API Key ID | `key_abc123` |
| `workspace_id` | 工作空间 ID | `ws_xyz` |
| `status` | 请求状态 | `success`, `error` |
| `status_code` | HTTP 状态码 | `200`, `400`, `429`, `500` |
| `error_type` | 错误类型 | `timeout`, `rate_limit`, `auth_failed` |
| `stream` | 是否流式 | `true`, `false` |
| `synthetic` | 是否合成测试 | `true`, `false` |

### 多维度分析示例

```promql
# 按 Provider + Model 统计请求
sum by (provider, model) (rate(orthic_gateway_requests_total[5m]))

# 按 Route 统计成本
sum by (route_id) (increase(orthic_gateway_cost_micro_cents_total[24h])) / 1000000

# 按 API Key 统计使用量
sum by (api_key_id) (rate(orthic_gateway_api_key_tokens_total[5m]))

# 排除合成流量
rate(orthic_gateway_requests_total{synthetic="false"}[5m])
```

---

## 配置

### Prometheus 导出

最常见的配置，暴露 `/metrics` 端点：

```yaml
metrics:
  enabled: true
  prometheus:
    enabled: true
    port: 9090
    path: /metrics
```

### OTLP 导出

导出到 OpenTelemetry Collector：

```yaml
metrics:
  enabled: true
  otlp:
    enabled: true
    endpoint: http://collector:4317
    protocol: grpc    # grpc | http
    interval_seconds: 15
```

### 双导出（推荐）

同时支持 Prometheus 拉取和 OTLP 推送：

```yaml
metrics:
  enabled: true
  prometheus:
    enabled: true
    port: 9090
  otlp:
    enabled: true
    endpoint: http://collector:4317
```

### 直方图桶配置

自定义延迟直方图的桶边界：

```yaml
metrics:
  histograms:
    latency_buckets: [0.01, 0.05, 0.1, 0.25, 0.5, 1, 2.5, 5, 10, 30]
    cost_buckets: [0.0001, 0.001, 0.01, 0.1, 1, 10]
```

---

## Grafana Dashboard

### 预置 Dashboard

Orthic 提供开箱即用的 Grafana Dashboard：

**Overview Dashboard（总览）**

| 面板 | 显示内容 |
|------|----------|
| QPS 趋势 | 每秒请求数曲线 |
| 成功率 | 成功/失败比例 |
| 延迟分位数 | P50/P95/P99 曲线 |
| Token 使用 | 输入/输出 Token 趋势 |
| 成本趋势 | 日/周/月成本曲线 |
| 活跃连接 | 当前连接数 |

**Provider Dashboard**

| 面板 | 显示内容 |
|------|----------|
| 请求分布 | 按 Provider 的请求饼图 |
| 可用性 | 各 Provider 可用性 |
| 延迟对比 | Provider 延迟热力图 |
| 错误分布 | 按 Provider 的错误类型 |
| 降级统计 | 降级使用情况 |

**Cost Dashboard（成本）**

| 面板 | 显示内容 |
|------|----------|
| 日成本 | 今日累计成本 |
| 月成本 | 本月累计成本 |
| 成本趋势 | 历史成本曲线 |
| 按 Provider | 成本分布饼图 |
| 按 Route | 各 Route 成本排名 |
| 预算使用 | 预算消耗进度 |

### 导入 Dashboard

```bash
# 方式 1: 下载 JSON 文件
curl -O https://github.com/anthropics/orthic/releases/download/latest/grafana-dashboards.zip
unzip grafana-dashboards.zip

# 方式 2: 通过 Grafana API 导入
curl -X POST http://grafana:3000/api/dashboards/db \
  -H "Content-Type: application/json" \
  -H "Authorization: Bearer your-api-key" \
  -d @orthic-overview.json
```

---

## 告警规则

### 推荐告警

```yaml
groups:
  - name: orthic-alerts
    rules:
      # 高错误率告警
      - alert: HighErrorRate
        expr: |
          (
            sum(rate(orthic_errors_total[5m]))
            /
            sum(rate(orthic_gateway_requests_total[5m]))
          ) > 0.05
        for: 5m
        labels:
          severity: warning
        annotations:
          summary: "错误率超过 5%"
          description: "当前错误率: {{ $value | humanizePercentage }}"

      # P99 延迟过高
      - alert: HighLatency
        expr: |
          histogram_quantile(0.99, rate(orthic_gateway_request_duration_seconds_bucket[5m]))
          > 10
        for: 5m
        labels:
          severity: warning
        annotations:
          summary: "P99 延迟超过 10 秒"
          description: "当前 P99 延迟: {{ $value | humanizeDuration }}"

      # 配额即将耗尽
      - alert: QuotaAlmostExhausted
        expr: orthic_quota_remaining / orthic_quota_limit < 0.1
        for: 2m
        labels:
          severity: warning
        annotations:
          summary: "配额剩余不足 10%"
          description: "Route {{ $labels.route_id }} 的 {{ $labels.quota_type }} 配额即将耗尽"

      # 日预算即将超限
      - alert: DailyBudgetAlmostExhausted
        expr: orthic_budget_daily_used_usd / orthic_budget_daily_limit_usd > 0.9
        for: 5m
        labels:
          severity: warning
        annotations:
          summary: "日预算使用超过 90%"

      # Provider 不可用
      - alert: ProviderUnavailable
        expr: orthic_provider_availability < 0.9
        for: 5m
        labels:
          severity: critical
        annotations:
          summary: "Provider {{ $labels.provider }} 可用性低于 90%"

      # 成本异常增长
      - alert: CostSpike
        expr: |
          rate(orthic_gateway_cost_total[1h]) >
          2 * avg_over_time(rate(orthic_gateway_cost_total[1h])[24h:1h])
        for: 10m
        labels:
          severity: warning
        annotations:
          summary: "成本异常增长（超过 24 小时平均值的 2 倍）"
```

---

## 性能优化

### 减少基数

高基数标签会影响性能。建议：

```yaml
metrics:
  # 限制 api_key_id 标签的基数
  high_cardinality_labels:
    api_key_id: false  # 不导出此标签

  # 或者使用聚合
  aggregation:
    enabled: true
    interval: 60s
```

### 采样

高流量场景可以采样记录：

```yaml
metrics:
  sampling:
    enabled: true
    rate: 0.1  # 采样 10%
    always_record:
      - errors  # 错误始终记录
```

---

## 常见问题

### Q: 成本指标的单位是什么？

A: 内部存储使用 **微美分**（micro_cents），1 美元 = 1,000,000 微美分。查询时除以 1000000 转换为美元。

```promql
# 转换为美元
increase(orthic_gateway_cost_total[24h]) / 1000000
```

### Q: 指标会影响性能吗？

A: 影响极小。指标收集是异步的，使用内存缓冲。在高负载测试中，指标开销 < 0.5ms。

### Q: 如何区分合成流量和真实流量？

A: 使用 `synthetic` 标签过滤：

```promql
# 仅真实流量
rate(orthic_gateway_requests_total{synthetic="false"}[5m])

# 仅合成流量
rate(orthic_gateway_requests_total{synthetic="true"}[5m])
```

### Q: 直方图桶应该如何配置？

A: 根据实际延迟分布调整。LLM 请求通常在 0.5-30 秒之间，推荐桶配置：

```yaml
latency_buckets: [0.1, 0.25, 0.5, 1, 2.5, 5, 10, 15, 30, 60]
```

### Q: 指标存储占用多少空间？

A: 取决于标签基数和保留时间。估算公式：

```
存储 ≈ 指标数 × 标签组合数 × 样本数/天 × 保留天数 × 8 字节
```

例如：50 指标 × 100 组合 × 5760 样本/天 × 15 天 ≈ 3.5 GB

---

## 下一步

- [审计日志](./logging.md) — 记录每个请求的详细信息
- [分布式追踪](./tracing.md) — 追踪请求的完整路径
- [预算控制](./budget.md) — 设置花费上限
