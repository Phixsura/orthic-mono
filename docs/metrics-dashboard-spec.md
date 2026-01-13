# Metrics Dashboard 指标文档

本文档梳理 Metrics Dashboard 中所有指标的定义、数据来源和计算方式。

---

## 数据来源概述

| 数据源 | API 端点 | 描述 |
|--------|----------|------|
| `usage/overview` | `GET /api/admin/usage/overview` | 总体统计摘要 |
| `usage/timeseries` | `GET /api/admin/usage/timeseries` | 时间序列数据 |
| `usage/by-route` | `GET /api/admin/usage/by-route` | 按 Route 聚合 |
| `usage/by-api-key` | `GET /api/admin/usage/by-api-key` | 按 API Key 聚合 |
| `usage/by-model` | `GET /api/admin/usage/by-model` | 按 Model 聚合 |
| `chat_logs` | 数据库表 | 请求日志原始数据 |

---

## 一、Overview Tab (总览)

### 1.1 Summary Cards (摘要卡片)

| 指标名称 | 显示名 | 数据来源 | 计算方式 |
|----------|--------|----------|----------|
| Total Requests | 总请求数 | `usage/overview.total_requests` | 直接取值 |
| Success Rate | 成功率 | `usage/overview.success_rate` | `(successful_requests / total_requests) * 100` |
| Total Tokens | 总 Token 数 | `usage/overview.total_tokens` | `total_input_tokens + total_output_tokens` |
| Total Cost | 总费用 | `usage/overview.total_cost` | 直接取值 (micro-cents → dollars) |
| Avg Latency | 平均延迟 | `usage/overview.avg_latency_ms` | 直接取值 |

### 1.2 Request Trend (请求趋势图)

| 指标名称 | 数据来源 | 计算方式 |
|----------|----------|----------|
| Request Count | `usage/timeseries[].request_count` | 每个时间桶的请求数 |

### 1.3 Token Usage Trend (Token 使用趋势)

| 指标名称 | 数据来源 | 计算方式 |
|----------|----------|----------|
| Input Tokens | `usage/timeseries[].input_tokens` | 每个时间桶的输入 token |
| Output Tokens | `usage/timeseries[].output_tokens` | 每个时间桶的输出 token |

### 1.4 Cost Trend (费用趋势)

| 指标名称 | 数据来源 | 计算方式 |
|----------|----------|----------|
| Total Cost | `usage/timeseries[].total_cost` | 每个时间桶的费用 |

---

## 二、Routes Tab (路由)

### 2.1 Summary Cards

| 指标名称 | 显示名 | 数据来源 | 计算方式 |
|----------|--------|----------|----------|
| Active Routes | 活跃路由数 | `usage/by-route.items.length` | 有请求的路由数量 |
| Total Requests | 总请求数 | `SUM(by-route[].request_count)` | 累加所有路由请求数 |
| Total Cost | 总费用 | `SUM(by-route[].total_cost)` | 累加所有路由费用 |
| Avg Latency | 平均延迟 | `AVG(by-route[].avg_latency_ms)` | 加权平均 |

### 2.2 Route Usage Table

| 字段 | 数据来源 | 说明 |
|------|----------|------|
| Route ID | `by-route[].route_id` | 路由标识 |
| Request Count | `by-route[].request_count` | 请求数 |
| Input Tokens | `by-route[].input_tokens` | 输入 token |
| Output Tokens | `by-route[].output_tokens` | 输出 token |
| Total Cost | `by-route[].total_cost` | 费用 |
| Avg Latency | `by-route[].avg_latency_ms` | 平均延迟 |

---

## 三、API Keys Tab (API 密钥)

### 3.1 Summary Cards

| 指标名称 | 显示名 | 数据来源 | 计算方式 |
|----------|--------|----------|----------|
| Keys in Use | 使用中密钥数 | `usage/by-api-key.items.length` | 有请求的 API Key 数量 |
| Total Requests | 总请求数 | `SUM(by-api-key[].request_count)` | 累加 |
| Success Rate | 成功率 | `AVG(by-api-key[].success_rate)` | 加权平均 |
| Total Cost | 总费用 | `SUM(by-api-key[].total_cost)` | 累加 |

### 3.2 Request Distribution (饼图)

| 指标名称 | 数据来源 | 说明 |
|----------|----------|------|
| 请求分布 | `by-api-key[].request_count` | 每个 Key 占比 |

### 3.3 Token Usage by Key (柱状图)

| 指标名称 | 数据来源 | 说明 |
|----------|----------|------|
| Input Tokens | `by-api-key[].input_tokens` | 输入 token |
| Output Tokens | `by-api-key[].output_tokens` | 输出 token |

### 3.4 Cost by API Key (横向柱状图)

| 指标名称 | 数据来源 | 说明 |
|----------|----------|------|
| Cost | `by-api-key[].total_cost` | 每个 Key 的费用 |

### 3.5 Detailed Metrics Table

| 字段 | 数据来源 | 说明 |
|------|----------|------|
| Key Name | 关联 `api_keys` 表 | API Key 名称 |
| Request Count | `by-api-key[].request_count` | 请求数 |
| Success Rate | `by-api-key[].success_rate` | 成功率 |
| Input Tokens | `by-api-key[].input_tokens` | 输入 token |
| Output Tokens | `by-api-key[].output_tokens` | 输出 token |
| Avg Latency | `by-api-key[].avg_latency_ms` | 平均延迟 |
| Total Cost | `by-api-key[].total_cost_formatted` | 费用 |

---

## 四、Providers Tab (提供商)

### 4.1 Summary Cards

| 指标名称 | 显示名 | 数据来源 | 计算方式 |
|----------|--------|----------|----------|
| Providers | 提供商数 | `groupBy(by-model, provider).length` | 去重 provider 数量 |
| Models | 模型数 | `by-model.items.length` | 使用的模型数量 |
| Total Requests | 总请求数 | `SUM(by-model[].request_count)` | 累加 |
| Total Cost | 总费用 | `SUM(by-model[].total_cost)` | 累加 |

### 4.2 QPS by Provider (折线图)

| 指标名称 | 数据来源 | 计算方式 |
|----------|----------|----------|
| QPS | `timeseries[].request_count` | `request_count / bucket_duration_seconds` |
| Provider 分布 | `by-model[]` 按 provider 聚合 | 根据每个 provider 的请求占比分配 |

**注意**: Provider 从 model 名称推断:
- `gpt-*`, `o1-*` → `openai`
- `claude-*` → `anthropic`
- `gemini-*` → `google`
- `deepseek-*` → `deepseek`
- `qwen-*` → `qwen`
- `doubao-*` → `doubao`

### 4.3 Input Tokens by Provider (折线图)

| 指标名称 | 数据来源 | 计算方式 |
|----------|----------|----------|
| Input Tokens | `timeseries[].input_tokens` | 按 provider 比例分配 |

### 4.4 Output Tokens by Provider (折线图)

| 指标名称 | 数据来源 | 计算方式 |
|----------|----------|----------|
| Output Tokens | `timeseries[].output_tokens` | 按 provider 比例分配 |

### 4.5 Latency Percentiles (4 个小图)

| 指标名称 | 数据来源 | 计算方式 |
|----------|----------|----------|
| P50 Latency | `by-model[].avg_latency_ms` | `avg_latency * 0.8` (模拟) |
| P90 Latency | `by-model[].avg_latency_ms` | `avg_latency * 1.3` (模拟) |
| P95 Latency | `by-model[].avg_latency_ms` | `avg_latency * 1.6` (模拟) |
| P99 Latency | `by-model[].avg_latency_ms` | `avg_latency * 2.2` (模拟) |

**TODO**: 需要后端提供真实的延迟分位数数据

### 4.6 Provider SLA (折线图)

| 指标名称 | 数据来源 | 计算方式 |
|----------|----------|----------|
| Success Rate | 模拟数据 | `98% + random(0, 1.5%)` |

**TODO**: 需要后端提供每个 provider 的真实成功率数据

### 4.7 Cost by Provider (横向柱状图)

| 指标名称 | 数据来源 | 计算方式 |
|----------|----------|----------|
| Cost | `groupBy(by-model, provider)` | 按 provider 聚合 cost |

### 4.8 Model Details Table

| 字段 | 数据来源 | 说明 |
|------|----------|------|
| Model | `by-model[].model` | 模型名称 |
| Provider | 从 model 推断 | 提供商 |
| Request Count | `by-model[].request_count` | 请求数 |
| Input Tokens | `by-model[].input_tokens` | 输入 token |
| Output Tokens | `by-model[].output_tokens` | 输出 token |
| Avg Latency | `by-model[].avg_latency_ms` | 平均延迟 |
| Total Cost | `by-model[].total_cost_formatted` | 费用 |

---

## 五、Errors Tab (错误)

### 5.1 Summary Cards

| 指标名称 | 显示名 | 数据来源 | 计算方式 |
|----------|--------|----------|----------|
| Total Errors | 总错误数 | `usage/overview.failed_requests` | 直接取值 |
| Error Rate | 错误率 | 计算 | `(failed_requests / total_requests) * 100` |
| 4xx Errors | 客户端错误 | `errorBreakdown` | `rate_limit + auth_error + bad_request + not_found` |
| 5xx Errors | 服务端错误 | `errorBreakdown` | `timeout + server_error + gateway_error` |

### 5.2 Error Breakdown (错误类型分布)

| 错误类型 | HTTP 状态码 | 说明 |
|----------|-------------|------|
| `rate_limit` | 429 | 速率限制 |
| `timeout` | 504/408 | 请求超时 |
| `auth_error` | 401/403 | 认证/授权错误 |
| `server_error` | 500 | 服务器内部错误 |
| `gateway_error` | 502/503 | 网关错误 |
| `bad_request` | 400 | 请求格式错误 |
| `not_found` | 404 | 资源未找到 |
| `context_length` | 400 | 上下文长度超限 |

**数据来源**: `useRealtimeErrorBreakdown` hook 或 Demo 模拟数据

**TODO**: 需要后端提供 `/usage/errors/breakdown` API

### 5.3 Error Trend by Type (折线图)

| 指标名称 | 数据来源 | 计算方式 |
|----------|----------|----------|
| 各错误类型数量 | `timeseries + errorBreakdown` | 按错误类型比例分配 |

### 5.4 Provider Error Count (折线图)

| 指标名称 | 数据来源 | 计算方式 |
|----------|----------|----------|
| Error Count | `by-model[]` 按 provider 聚合 | 模拟: `request_count * 0.02` |

**TODO**: 需要后端提供每个 provider 的真实错误数

### 5.5 Provider Error Rate (折线图)

| 指标名称 | 数据来源 | 计算方式 |
|----------|----------|----------|
| Error Rate | 模拟数据 | `errors / requests * 100` |

### 5.6 HTTP Status Code Cards (4 个卡片)

| 状态码 | 说明 | 数据来源 |
|--------|------|----------|
| 429 | Rate Limit | `errorBreakdown.rate_limit` |
| 401/403 | Auth Error | `errorBreakdown.auth_error` |
| 500 | Server Error | `errorBreakdown.server_error` |
| 502/503 | Gateway/Timeout | `errorBreakdown.timeout + gateway_error` |

### 5.7 Top Error Routes (横向柱状图)

| 指标名称 | 数据来源 | 说明 |
|----------|----------|------|
| Route | 模拟数据 | 错误最多的路由 |
| Error Count | 模拟数据 | 该路由的错误数 |
| Error Rate | 模拟数据 | `errors / requests * 100` |

**TODO**: 需要后端提供 `/usage/errors/by-route` API

### 5.8 Error Details Table

| 字段 | 数据来源 | 说明 |
|------|----------|------|
| Error Type | `errorBreakdown[].error_type` | 错误类型 |
| Count | `errorBreakdown[].count` | 错误数量 |
| % of Total | 计算 | `count / total_errors * 100` |
| Top Provider | 模拟数据 | 该错误最多的 provider |
| Top Route | 模拟数据 | 该错误最多的 route |
| Trend | 模拟数据 | 趋势方向 (↑/↓) |

---

## 六、Costs Tab (费用)

### 6.1 Summary Cards

| 指标名称 | 显示名 | 数据来源 | 计算方式 |
|----------|--------|----------|----------|
| Total Cost | 总费用 | `usage/overview.total_cost` | 直接取值 |
| Input Cost | 输入费用 | 计算 | 按输入 token 计费 |
| Output Cost | 输出费用 | 计算 | 按输出 token 计费 |
| Cost/Request | 单请求费用 | 计算 | `total_cost / total_requests` |

### 6.2 Cost Trend (折线图)

| 指标名称 | 数据来源 | 计算方式 |
|----------|----------|----------|
| Daily Cost | `usage/timeseries[].total_cost` | 每个时间桶的费用 |

### 6.3 Cost by Model (表格/图表)

| 指标名称 | 数据来源 | 说明 |
|----------|----------|------|
| Model Cost | `by-model[].total_cost` | 每个模型的费用 |
| Change % | Demo 数据 | 环比变化 |
| Trend | Demo 数据 | 7 天趋势 |

### 6.4 Cost by Route (表格/图表)

| 指标名称 | 数据来源 | 说明 |
|----------|----------|------|
| Route Cost | `by-route[].total_cost` | 每个路由的费用 |

### 6.5 Cache Stats (缓存统计)

| 指标名称 | 数据来源 | 说明 |
|----------|----------|------|
| Hit Rate | Demo 数据 | 缓存命中率 |
| Total Hits | Demo 数据 | 总命中数 |
| Total Savings | Demo 数据 | 节省费用 |

**TODO**: 需要后端提供缓存统计 API

### 6.6 Budget (预算)

| 指标名称 | 数据来源 | 说明 |
|----------|----------|------|
| Monthly Budget | Demo 数据 | 月度预算 |
| Current Spent | Demo 数据 | 当前消费 |
| Usage % | Demo 数据 | 使用百分比 |

**TODO**: 需要后端提供预算管理 API

---

## 七、Explorer Tab (探索器)

### 7.1 可选指标

| 指标 ID | 指标名称 | 类型 |
|---------|----------|------|
| `airlock_requests_total` | Total Requests | Counter |
| `airlock_request_duration_seconds` | Latency (Duration) | Histogram |
| `airlock_ttft_seconds` | Time to First Token (TTFT) | Histogram |
| `airlock_cost_total` | Total Cost | Counter |
| `airlock_provider_errors_total` | Provider Errors | Counter |
| `airlock_quota_usage` | Quota Usage | Gauge |

### 7.2 可选维度

| 维度 ID | 维度名称 |
|---------|----------|
| `none` | None (Aggregate) |
| `provider` | Provider |
| `model` | Model |
| `api_key` | API Key |
| `route` | Route |
| `status` | Status Code |

---

## 八、实时数据 Hook

### useRealtimeMetricsOverview

| 返回字段 | 数据来源 | 说明 |
|----------|----------|------|
| total_requests | `usage/realtime` | 实时请求数 |
| failed_requests | `usage/realtime` | 实时失败数 |
| success_rate | 计算 | 实时成功率 |

### useRealtimeErrorBreakdown

| 返回字段 | 数据来源 | 说明 |
|----------|----------|------|
| error_type | 需后端实现 | 错误类型 |
| count | 需后端实现 | 错误数量 |

---

## 九、待补充的后端 API

以下指标目前使用模拟数据,需要后端提供真实 API:

| 指标/功能 | 建议 API | 优先级 |
|-----------|----------|--------|
| 延迟分位数 (P50/P90/P95/P99) | `GET /usage/latency-percentiles` | 高 |
| Provider 成功率/SLA | `GET /usage/by-provider` | 高 |
| 错误类型分布 | `GET /usage/errors/breakdown` | 高 |
| 按 Route 的错误统计 | `GET /usage/errors/by-route` | 中 |
| 按 Provider 的错误统计 | `GET /usage/errors/by-provider` | 中 |
| 缓存统计 | `GET /usage/cache-stats` | 低 |
| 预算管理 | `GET /billing/budget` | 低 |
| 费用异常检测 | `GET /usage/cost-anomalies` | 低 |
| 时段热力图 | `GET /usage/hourly-heatmap` | 低 |

---

## 十、数据库表依赖

| 表名 | 用途 |
|------|------|
| `usage_records` | 请求记录聚合 |
| `chat_logs` | 请求日志详情 |
| `api_keys` | API Key 元数据 |
| `routes` | Route 元数据 |
| `model_providers` | Provider 元数据 |

---

## 附录: 费用计算

费用存储为 **micro-cents** (微分):
- 1 dollar = 100 cents = 100,000,000 micro-cents
- 显示时: `dollars = micro_cents / 100_000_000`

Token 计费示例 (Demo 数据):
- Input: $0.0025 / 1K tokens
- Output: $0.01 / 1K tokens
