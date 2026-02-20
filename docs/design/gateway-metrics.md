# Orthic Gateway Metrics 系统设计

本文档描述 Orthic Gateway 的指标系统设计，对标 Portkey 的 40+ 指标能力，通过 **15 个基础指标 + 15 个标签维度 = 42+ 派生指标**。

## 目录

1. [竞品对标](#竞品对标)
2. [指标体系设计](#指标体系设计)
3. [基础指标定义](#基础指标定义)
4. [标签维度设计](#标签维度设计)
5. [派生指标矩阵](#派生指标矩阵)
6. [Dashboard 设计](#dashboard-设计)
7. [合成流量系统](#合成流量系统)
8. [Mock Provider](#mock-provider)
9. [数据库 Schema](#数据库-schema)
10. [API 接口](#api-接口)
11. [前端控制面板](#前端控制面板)
12. [验证与测试](#验证与测试)

---

## 竞品对标

### Portkey 指标能力 (参考)

Portkey 提供 40+ 指标、15+ 过滤器、6 个 Dashboard Tab：

| Tab | 指标 | 说明 |
|-----|------|------|
| **Overview** | Requests, Tokens, Cost, Latency, Success Rate | 总览 |
| **Models** | Per-model breakdown | 按模型分析 |
| **Prompts** | Prompt analytics | 提示词分析 |
| **Users** | Per-user metrics | 用户维度 |
| **Errors** | Error breakdown by type | 错误分析 |
| **Logs** | Request logs with filtering | 日志查询 |

### Orthic Gateway 设计目标

| 能力 | Portkey | Orthic Gateway |
|------|---------|---------|
| 基础指标 | ~15 | 15 |
| 过滤维度 | 15+ | 15 |
| 派生指标 | 40+ | 42+ |
| Dashboard Tab | 6 | 6 |
| 实时性 | 秒级 | 秒级 |
| 下钻能力 | 支持 | 支持 |

---

## 指标体系设计

### 设计原则

1. **简单性**: 基础指标少而精，通过标签组合派生
2. **稳定性**: 指标名一旦定义不轻易变更
3. **实时性**: Prometheus 秒级采集，实时展示
4. **可下钻**: 平台级 → 工作区 → Route → API Key → Provider/Model

### 架构图

```
┌──────────────────────────────────────────────────────────────────────────────────┐
│                              Orthic Gateway                                      │
├──────────────────────────────────────────────────────────────────────────────────┤
│                                                                                   │
│   ┌──────────────────┐                      ┌──────────────────┐                 │
│   │   Real Traffic   │                      │   Mock Traffic   │                 │
│   │   (用户请求)     │                      │   (合成流量)     │                 │
│   └────────┬─────────┘                      └────────┬─────────┘                 │
│            │                                         │                            │
│            │         ┌───────────────────────────────┘                            │
│            │         │                                                            │
│            ▼         ▼                                                            │
│   ┌──────────────────────────────────────────────────────────────────────────┐   │
│   │                         Gateway Pipeline                                  │   │
│   │  ┌─────────┐  ┌─────────┐  ┌─────────┐  ┌─────────┐  ┌─────────────────┐ │   │
│   │  │  Auth   │→ │  Quota  │→ │ Billing │→ │ Forward │→ │ Usage & Audit   │ │   │
│   │  └────┬────┘  └────┬────┘  └────┬────┘  └────┬────┘  └────────┬────────┘ │   │
│   │       │            │            │            │                 │          │   │
│   │       ▼            ▼            ▼            ▼                 ▼          │   │
│   │  ┌────────────────────────────────────────────────────────────────────┐  │   │
│   │  │                    Metrics Recording Layer                         │  │   │
│   │  │  record_request()  record_tokens()  record_cost()  record_error()  │  │   │
│   │  │  update_quota()    record_latency()  update_connections()          │  │   │
│   │  └────────────────────────────────────────────────────────────────────┘  │   │
│   └──────────────────────────────────────────────────────────────────────────┘   │
│            │                                         │                            │
│            ▼                                         ▼                            │
│   ┌──────────────────┐                      ┌──────────────────┐                 │
│   │  Real Provider   │                      │  Mock Provider   │                 │
│   │  (OpenAI, etc.)  │                      │  (内置模拟响应)  │                 │
│   └──────────────────┘                      └──────────────────┘                 │
│                                                                                   │
├──────────────────────────────────────────────────────────────────────────────────┤
│                                                                                   │
│   ┌──────────────────────────────────────────────────────────────────────────┐   │
│   │                     Prometheus Exporter (:9090/metrics)                   │   │
│   │                                                                           │   │
│   │   15 Base Metrics  ×  15 Label Dimensions  =  42+ Derived Metrics        │   │
│   │                                                                           │   │
│   │   Counters: requests_total, tokens_input, tokens_output, cost_total      │   │
│   │   Histograms: request_duration_seconds, provider_latency_seconds         │   │
│   │   Gauges: quota_usage, credit_balance, active_connections                │   │
│   └──────────────────────────────────────────────────────────────────────────┘   │
│                                                                                   │
└──────────────────────────────────────────────────────────────────────────────────┘
                                         │
                                         ▼
         ┌───────────────────────────────┼───────────────────────────────┐
         │                               │                               │
         ▼                               ▼                               ▼
┌─────────────────┐           ┌─────────────────┐           ┌─────────────────┐
│   Prometheus    │           │     Grafana     │           │    Console      │
│   (时序存储)    │◄─────────▶│   (可视化面板)  │           │   (Dashboard)   │
│                 │           │                 │           │                 │
│  - 数据采集     │           │  - 自定义面板   │           │  - Overview     │
│  - 长期存储     │           │  - 告警规则     │           │  - Routes       │
│  - PromQL 查询  │           │  - 图表展示     │           │  - API Keys     │
└─────────────────┘           └─────────────────┘           │  - Providers    │
                                                            │  - Errors       │
                                                            │  - Costs        │
                                                            └─────────────────┘
```

**核心流程说明：**

1. **流量入口**: 真实用户请求和合成流量(Mock Traffic)走同一个 Pipeline
2. **Pipeline 处理**: Auth → Quota → Billing → Forward → Usage & Audit
3. **Metrics 记录**: 每个 Handler 在处理时记录相关指标
4. **Provider 分发**: 真实请求转发到 Real Provider，合成流量使用 Mock Provider
5. **指标导出**: Prometheus Exporter 暴露所有指标
6. **多端消费**: Prometheus 存储、Grafana 可视化、Console Dashboard 展示

---

## 基础指标定义

### 15 个基础 Prometheus 指标

#### 1. 请求指标 (Request Metrics) - 4 个

| # | 指标名 | 类型 | 说明 |
|---|--------|------|------|
| 1 | `orthic_gateway_requests_total` | Counter | 请求总数 |
| 2 | `orthic_gateway_request_duration_seconds` | Histogram | 请求延迟分布 (P50/P90/P99) |
| 3 | `orthic_request_tokens_input` | Counter | 输入 token 总数 |
| 4 | `orthic_request_tokens_output` | Counter | 输出 token 总数 |

#### 2. Provider 指标 (Provider Metrics) - 3 个

| # | 指标名 | 类型 | 说明 |
|---|--------|------|------|
| 5 | `orthic_provider_requests_total` | Counter | Provider 请求数 |
| 6 | `orthic_gateway_provider_errors_total` | Counter | Provider 错误数 |
| 7 | `orthic_provider_latency_seconds` | Histogram | Provider 响应延迟 |

#### 3. 配额指标 (Quota Metrics) - 3 个

| # | 指标名 | 类型 | 说明 |
|---|--------|------|------|
| 8 | `orthic_gateway_quota_usage` | Gauge | 配额使用率 (0-1) |
| 9 | `orthic_quota_exceeded_total` | Counter | 配额超限次数 |
| 10 | `orthic_quota_remaining` | Gauge | 剩余配额 |

#### 4. 成本指标 (Cost Metrics) - 3 个

| # | 指标名 | 类型 | 说明 |
|---|--------|------|------|
| 11 | `orthic_gateway_cost_total` | Counter | 累计成本 (USD cents) |
| 12 | `orthic_credit_balance` | Gauge | 信用余额 |
| 13 | `orthic_credit_consumed_total` | Counter | 信用消耗 |

#### 5. 连接指标 (Connection Metrics) - 2 个

| # | 指标名 | 类型 | 说明 |
|---|--------|------|------|
| 14 | `orthic_active_connections` | Gauge | 活跃连接数 |
| 15 | `orthic_stream_connections` | Gauge | 流式连接数 |

---

## 标签维度设计

### 15 个标签维度

| # | 标签名 | 说明 | 示例值 |
|---|--------|------|--------|
| 1 | `workspace_id` | 工作区 ID | ws_xxx |
| 2 | `organization_id` | 组织 ID | org_xxx |
| 3 | `route_id` | 路由 ID | rt_xxx |
| 4 | `route_name` | 路由名称 | my-gpt4-route |
| 5 | `api_key_id` | API Key ID | key_xxx |
| 6 | `api_key_name` | API Key 名称 | production-key |
| 7 | `provider` | Provider 类型 | openai, anthropic, deepseek |
| 8 | `provider_id` | Provider ID | prv_xxx |
| 9 | `model` | 模型名称 | gpt-4, claude-3-opus |
| 10 | `status` | 请求状态 | success, error |
| 11 | `error_type` | 错误类型 | timeout, rate_limit, auth, server_error |
| 12 | `quota_type` | 配额类型 | rpm, tpm, rpd, tpd |
| 13 | `stream` | 是否流式 | true, false |
| 14 | `cache_hit` | 缓存命中 | true, false |
| 15 | `region` | 区域 | us-east-1, ap-northeast-1 |

### 标签分层

```
Platform Level (所有请求)
    │
    ├── organization_id
    │       │
    │       └── workspace_id
    │               │
    │               ├── route_id / route_name
    │               │       │
    │               │       └── provider / provider_id / model
    │               │
    │               └── api_key_id / api_key_name
    │
    └── status / error_type / quota_type / stream / cache_hit
```

---

## 派生指标矩阵

通过基础指标 + 标签组合，可以派生出 42+ 业务指标：

### Overview Tab (8 个指标)

| # | 派生指标 | PromQL | 说明 |
|---|----------|--------|------|
| 1 | 总请求数 | `sum(orthic_gateway_requests_total)` | 平台总请求 |
| 2 | 请求速率 | `sum(rate(orthic_gateway_requests_total[5m]))` | QPS |
| 3 | 成功率 | `sum(rate(...{status="success"}[5m])) / sum(rate(...[5m]))` | 成功百分比 |
| 4 | P50 延迟 | `histogram_quantile(0.5, ...)` | 中位数延迟 |
| 5 | P99 延迟 | `histogram_quantile(0.99, ...)` | 长尾延迟 |
| 6 | 总 Token 数 | `sum(orthic_request_tokens_input + orthic_request_tokens_output)` | Token 消耗 |
| 7 | 总成本 | `sum(orthic_gateway_cost_total)` | USD |
| 8 | 活跃连接 | `orthic_active_connections` | 当前连接数 |

### Routes Tab (8 个指标)

| # | 派生指标 | PromQL | 说明 |
|---|----------|--------|------|
| 9 | Route 请求数 | `sum by (route_name)(orthic_gateway_requests_total)` | 每 Route 请求数 |
| 10 | Route 成功率 | `... by (route_name)` | 每 Route 成功率 |
| 11 | Route 延迟 | `histogram_quantile(0.99, ... by (route_name, le))` | 每 Route P99 |
| 12 | Route Token | `sum by (route_name)(orthic_request_tokens_*)` | 每 Route Token |
| 13 | Route 成本 | `sum by (route_name)(orthic_gateway_cost_total)` | 每 Route 成本 |
| 14 | Route 错误分布 | `sum by (route_name, error_type)(...)` | 错误类型分布 |
| 15 | Route 配额使用 | `orthic_gateway_quota_usage{route_id="..."}` | 配额使用率 |
| 16 | Route 流式比例 | `... {stream="true"} / total` | 流式请求占比 |

### API Keys Tab (8 个指标)

| # | 派生指标 | PromQL | 说明 |
|---|----------|--------|------|
| 17 | Key 请求数 | `sum by (api_key_name)(orthic_gateway_requests_total)` | 每 Key 请求数 |
| 18 | Key 成功率 | `... by (api_key_name)` | 每 Key 成功率 |
| 19 | Key 延迟 | `histogram_quantile(0.99, ... by (api_key_name, le))` | 每 Key P99 |
| 20 | Key Token | `sum by (api_key_name)(orthic_request_tokens_*)` | 每 Key Token |
| 21 | Key 成本 | `sum by (api_key_name)(orthic_gateway_cost_total)` | 每 Key 成本 |
| 22 | Key 配额使用 | `orthic_gateway_quota_usage{api_key_id="..."}` | 配额使用率 |
| 23 | Key 超限次数 | `sum by (api_key_name)(orthic_quota_exceeded_total)` | 超限次数 |
| 24 | Key 日活跃度 | `count(... > 0) by (api_key_name)` | 活跃 Key 数 |

### Providers Tab (8 个指标)

| # | 派生指标 | PromQL | 说明 |
|---|----------|--------|------|
| 25 | Provider 请求数 | `sum by (provider)(orthic_provider_requests_total)` | 每 Provider 请求 |
| 26 | Provider 成功率 | `... by (provider)` | Provider 成功率 |
| 27 | Provider 延迟 | `histogram_quantile(0.99, ... by (provider, le))` | Provider P99 |
| 28 | Provider 错误率 | `sum by (provider)(orthic_gateway_provider_errors_total) / ...` | 错误率 |
| 29 | Provider 错误分布 | `sum by (provider, error_type)(...)` | 错误类型分布 |
| 30 | Model 请求分布 | `sum by (provider, model)(...)` | 模型使用分布 |
| 31 | Model 成本 | `sum by (provider, model)(orthic_gateway_cost_total)` | 每模型成本 |
| 32 | Provider 可用性 | `1 - (errors / total)` | 可用性百分比 |

### Errors Tab (6 个指标)

| # | 派生指标 | PromQL | 说明 |
|---|----------|--------|------|
| 33 | 总错误数 | `sum(orthic_gateway_requests_total{status="error"})` | 错误总数 |
| 34 | 错误率趋势 | `rate(...{status="error"}[5m])` | 错误速率 |
| 35 | 错误类型分布 | `sum by (error_type)(orthic_gateway_provider_errors_total)` | 按类型分 |
| 36 | Timeout 错误 | `sum(...{error_type="timeout"})` | 超时数 |
| 37 | Rate Limit 错误 | `sum(...{error_type="rate_limit"})` | 限流数 |
| 38 | Auth 错误 | `sum(...{error_type="auth"})` | 认证错误 |

### Cost Tab (4 个指标)

| # | 派生指标 | PromQL | 说明 |
|---|----------|--------|------|
| 39 | 日成本 | `increase(orthic_gateway_cost_total[24h])` | 每日成本 |
| 40 | 成本趋势 | `rate(orthic_gateway_cost_total[1h]) * 3600 * 24` | 日均成本 |
| 41 | 信用余额 | `orthic_credit_balance` | 剩余信用 |
| 42 | Token 单价 | `cost / tokens` | 平均 Token 单价 |

### 总计：42 个派生指标

---

## Dashboard 设计

### 6 个 Tab 布局

```
┌─────────────────────────────────────────────────────────────────────────┐
│  [Overview] [Routes] [API Keys] [Providers] [Errors] [Costs]           │
├─────────────────────────────────────────────────────────────────────────┤
│                                                                         │
│  ┌─────────────────────────────────────────────────────────────────┐   │
│  │                    Time Range Selector                          │   │
│  │  [Last 1h] [Last 24h] [Last 7d] [Last 30d] [Custom]            │   │
│  └─────────────────────────────────────────────────────────────────┘   │
│                                                                         │
│  ┌─────────────────────────────────────────────────────────────────┐   │
│  │                    Filter Bar                                    │   │
│  │  Workspace: [All ▼]  Route: [All ▼]  Provider: [All ▼]         │   │
│  │  API Key: [All ▼]    Status: [All ▼]  Model: [All ▼]           │   │
│  └─────────────────────────────────────────────────────────────────┘   │
│                                                                         │
│  ┌─────────┐ ┌─────────┐ ┌─────────┐ ┌─────────┐ ┌─────────┐          │
│  │ Requests│ │ Success │ │ Latency │ │ Tokens  │ │  Cost   │          │
│  │  12.5K  │ │  98.5%  │ │  245ms  │ │  1.2M   │ │ $45.67  │          │
│  └─────────┘ └─────────┘ └─────────┘ └─────────┘ └─────────┘          │
│                                                                         │
│  ┌─────────────────────────────────────────────────────────────────┐   │
│  │                    Requests Over Time                           │   │
│  │  ▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄     │   │
│  │  ████████████████████████████████████████████████████████     │   │
│  └─────────────────────────────────────────────────────────────────┘   │
│                                                                         │
│  ┌────────────────────────┐  ┌────────────────────────────────────┐   │
│  │   Latency Distribution │  │     Top Routes by Requests         │   │
│  │        (Histogram)     │  │  1. production-gpt4     5,234      │   │
│  │     ▄                  │  │  2. staging-claude      3,122      │   │
│  │    ▄█▄                 │  │  3. dev-deepseek        2,456      │   │
│  │   ▄███▄▄               │  │  4. test-mixtral        1,234      │   │
│  │  ▄██████▄▄▄            │  │  5. demo-gpt35           456       │   │
│  └────────────────────────┘  └────────────────────────────────────┘   │
│                                                                         │
└─────────────────────────────────────────────────────────────────────────┘
```

### 下钻路径

```
Platform Overview
    │
    ├─► Click Route Card
    │       └─► Route Detail Page
    │               ├─► Requests by Model
    │               ├─► Latency Trend
    │               ├─► Error Breakdown
    │               └─► Cost Breakdown
    │
    ├─► Click API Key Card
    │       └─► API Key Detail Page
    │               ├─► Usage Over Time
    │               ├─► Quota Status
    │               └─► Cost Attribution
    │
    └─► Click Provider Card
            └─► Provider Detail Page
                    ├─► Model Usage Distribution
                    ├─► Error Analysis
                    └─► Latency Percentiles
```

---

## 合成流量系统

### 概述

合成流量系统用于在生产环境中验证指标系统工作正常，无需依赖真实用户流量。

**核心原则：Mock 的是 Provider 响应，不是 Metrics。指标走完整 Pipeline，数据是真实记录的。**

### 组件

1. **SyntheticRunner**: 后台任务，按配置生成模拟请求
2. **SyntheticConfig**: 存储在数据库的配置
3. **ScenarioTemplate**: 预定义的场景模板
4. **Mock Provider**: 不发网络请求的模拟 Provider

### 流程

```
┌─────────────┐     ┌─────────────┐     ┌─────────────┐
│   Console   │────▶│   Database  │────▶│   Gateway   │
│   (配置)    │     │  (Config)   │     │  (Runner)   │
└─────────────┘     └─────────────┘     └──────┬──────┘
                                               │
                    ┌──────────────────────────┘
                    ▼
        ┌───────────────────────┐
        │   Synthetic Request   │
        │   (走完整 Pipeline)   │
        └───────────┬───────────┘
                    │
                    ▼
        ┌───────────────────────┐
        │    Mock Provider      │
        │   (模拟 LLM 响应)     │
        └───────────┬───────────┘
                    │
                    ▼
        ┌───────────────────────┐
        │   Metrics Recorded    │
        │   (真实指标记录)      │
        └───────────────────────┘
```

### 配置示例

```yaml
# orthic.yaml
synthetic_traffic:
  enabled: true
  requests_per_minute: 60  # 每分钟 60 个请求

  scenarios:
    # 70% 正常成功
    - scenario:
        type: success
        latency_range: [100, 500]
        tokens_range: [100, 2000]
      weight: 0.70

    # 10% 慢请求 (>1s)
    - scenario:
        type: slow
        latency_range: [1000, 3000]
      weight: 0.10

    # 10% 错误
    - scenario:
        type: error
        error_type: server_error
      weight: 0.05
    - scenario:
        type: error
        error_type: rate_limit
      weight: 0.05

    # 10% 配额相关
    - scenario:
        type: quota_exceeded
        quota_type: rpm
      weight: 0.05
    - scenario:
        type: quota_exceeded
        quota_type: tpm
      weight: 0.05
```

---

## Mock Provider

### 设计

Mock Provider 是一个特殊的 Provider，不发送真实网络请求，而是根据配置返回模拟响应。

### Provider 配置

```sql
-- 在数据库中创建 Mock Provider
INSERT INTO model_providers (
    id, name, provider_type, mode, base_url, source, enabled, metadata
) VALUES (
    'prv_mock_internal',
    'Mock Provider',
    'mock',
    'openai',
    'internal://mock',
    'platform',
    true,
    '{
        "behavior": "success",
        "latency_min": 100,
        "latency_max": 500,
        "tokens_min": 100,
        "tokens_max": 2000,
        "response_template": "This is a mock response with {tokens} tokens."
    }'
);
```

### 行为类型

| 行为 | 说明 | 配置参数 |
|------|------|----------|
| `success` | 正常成功响应 | latency_min/max, tokens_min/max |
| `slow` | 慢响应 | latency_min/max (较大值) |
| `error` | 返回错误 | error_type, error_message |
| `timeout` | 模拟超时 | timeout_ms |

### 实现逻辑

```rust
// forwarder.rs
impl DynamicForwarder {
    pub async fn chat_once(&self, provider: &Provider, req: &ChatRequest, ...) {
        // 检测 mock provider
        if provider.provider_type == "mock"
            || provider.base_url.starts_with("internal://mock") {
            return self.mock_chat(provider, req).await;
        }
        // 正常转发...
    }

    async fn mock_chat(&self, provider: &Provider, req: &ChatRequest) -> Result<ChatResponse> {
        let config: MockConfig = provider.metadata
            .as_ref()
            .and_then(|m| serde_json::from_value(m.clone()).ok())
            .unwrap_or_default();

        // 模拟延迟
        let delay = rand::thread_rng()
            .gen_range(config.latency_min..config.latency_max);
        tokio::time::sleep(Duration::from_millis(delay)).await;

        match config.behavior.as_str() {
            "error" => Err(ProviderError::Request(config.error_message)),
            _ => Ok(self.generate_mock_response(req, &config)),
        }
    }
}
```

---

## 数据库 Schema

### synthetic_traffic_config

存储每个 workspace 的合成流量配置。

```sql
CREATE TABLE synthetic_traffic_config (
    id VARCHAR(32) PRIMARY KEY DEFAULT gen_id('stc'),
    workspace_id VARCHAR(32) NOT NULL REFERENCES workspaces(id),

    -- 开关控制
    enabled BOOLEAN DEFAULT false,

    -- 流量配置
    requests_per_minute INTEGER DEFAULT 10,

    -- 场景配置 (JSON Array)
    scenarios JSONB NOT NULL DEFAULT '[]',

    -- 使用哪个 route 和 API key
    route_id VARCHAR(32) REFERENCES routes(id),
    api_key_id VARCHAR(32) REFERENCES api_keys(id),

    -- 运行状态
    is_running BOOLEAN DEFAULT false,
    started_at TIMESTAMPTZ,
    requests_sent BIGINT DEFAULT 0,

    created_at TIMESTAMPTZ DEFAULT NOW(),
    updated_at TIMESTAMPTZ DEFAULT NOW(),

    UNIQUE(workspace_id)
);

-- 索引
CREATE INDEX idx_synthetic_config_workspace ON synthetic_traffic_config(workspace_id);
CREATE INDEX idx_synthetic_config_running ON synthetic_traffic_config(is_running) WHERE is_running = true;
```

### synthetic_scenarios

预定义的场景模板。

```sql
CREATE TABLE synthetic_scenarios (
    id VARCHAR(32) PRIMARY KEY DEFAULT gen_id('scn'),
    name VARCHAR(100) NOT NULL,
    description TEXT,

    -- 场景类型
    scenario_type VARCHAR(20) NOT NULL,  -- 'success', 'error', 'slow', 'quota'

    -- 场景配置
    config JSONB NOT NULL,

    -- 是否系统内置
    is_system BOOLEAN DEFAULT false,

    created_at TIMESTAMPTZ DEFAULT NOW()
);

-- 内置场景
INSERT INTO synthetic_scenarios (id, name, description, scenario_type, config, is_system) VALUES
('scn_success_fast', 'Fast Success', '快速成功响应 (50-200ms)', 'success',
 '{"latency_ms": [50, 200], "tokens": [100, 500]}', true),

('scn_success_normal', 'Normal Success', '正常成功响应 (200-800ms)', 'success',
 '{"latency_ms": [200, 800], "tokens": [500, 2000]}', true),

('scn_success_slow', 'Slow Success', '慢速成功响应 (1-3s)', 'success',
 '{"latency_ms": [1000, 3000], "tokens": [1000, 4000]}', true),

('scn_error_ratelimit', 'Rate Limit Error', 'Provider 限流错误', 'error',
 '{"error_type": "rate_limit", "status": 429}', true),

('scn_error_auth', 'Auth Error', '认证错误', 'error',
 '{"error_type": "auth", "status": 401}', true),

('scn_error_server', 'Server Error', '服务器内部错误', 'error',
 '{"error_type": "server_error", "status": 500}', true),

('scn_error_timeout', 'Timeout Error', '请求超时', 'error',
 '{"error_type": "timeout", "timeout_ms": 30000}', true),

('scn_quota_rpm', 'RPM Quota Exceeded', 'RPM 配额超限', 'quota',
 '{"quota_type": "rpm"}', true),

('scn_quota_tpm', 'TPM Quota Exceeded', 'TPM 配额超限', 'quota',
 '{"quota_type": "tpm"}', true),

('scn_quota_tpd', 'TPD Quota Exceeded', 'TPD 配额超限', 'quota',
 '{"quota_type": "tpd"}', true);
```

### scenarios JSON 格式

```json
// synthetic_traffic_config.scenarios 字段格式
[
  {
    "scenario_id": "scn_success_fast",
    "weight": 0.4,
    "overrides": null
  },
  {
    "scenario_id": "scn_success_normal",
    "weight": 0.3,
    "overrides": {
      "tokens": [200, 1000]
    }
  },
  {
    "scenario_id": "scn_error_server",
    "weight": 0.1,
    "overrides": null
  },
  {
    "scenario_id": "scn_quota_rpm",
    "weight": 0.2,
    "overrides": null
  }
]
```

---

## API 接口

### 场景管理

```
GET  /api/synthetic/scenarios
```

获取所有可用场景模板。

**Response:**
```json
{
  "scenarios": [
    {
      "id": "scn_success_fast",
      "name": "Fast Success",
      "description": "快速成功响应 (50-200ms)",
      "scenario_type": "success",
      "config": {
        "latency_ms": [50, 200],
        "tokens": [100, 500]
      },
      "is_system": true
    }
  ]
}
```

### 配置管理

```
GET  /api/synthetic/config
POST /api/synthetic/config
```

获取/更新合成流量配置。

**Request (POST):**
```json
{
  "requests_per_minute": 30,
  "route_id": "rt_xxx",
  "api_key_id": "key_xxx",
  "scenarios": [
    {"scenario_id": "scn_success_fast", "weight": 0.5},
    {"scenario_id": "scn_success_normal", "weight": 0.3},
    {"scenario_id": "scn_error_server", "weight": 0.1},
    {"scenario_id": "scn_quota_rpm", "weight": 0.1}
  ]
}
```

**验证规则:**
- `scenarios.weight` 总和必须等于 1.0
- 每个 `scenario_id` 必须存在于 `synthetic_scenarios` 表
- `route_id` 和 `api_key_id` 必须存在且属于当前 workspace

### 控制接口

```
POST /api/synthetic/start
POST /api/synthetic/stop
GET  /api/synthetic/status
```

**Status Response:**
```json
{
  "running": true,
  "started_at": "2025-01-08T10:00:00Z",
  "duration_seconds": 3600,
  "requests_sent": 1800,
  "stats": {
    "success_count": 1440,
    "error_count": 180,
    "quota_exceeded_count": 180,
    "avg_latency_ms": 350,
    "p99_latency_ms": 2500
  }
}
```

### 测试接口

```
POST /api/synthetic/test
```

发送单次测试请求。

**Request:**
```json
{
  "scenario_id": "scn_success_fast",
  "overrides": {
    "tokens": [500, 500]
  }
}
```

**Response:**
```json
{
  "success": true,
  "latency_ms": 150,
  "tokens": {
    "input": 50,
    "output": 500
  },
  "metrics_recorded": [
    "orthic_gateway_requests_total",
    "orthic_gateway_request_duration_seconds",
    "orthic_request_tokens_input",
    "orthic_request_tokens_output"
  ]
}
```

---

## 前端控制面板

### UI 设计

```
┌─────────────────────────────────────────────────────────────────┐
│  Synthetic Traffic Control                              [Stop]  │
├─────────────────────────────────────────────────────────────────┤
│                                                                 │
│  Status: ● Running    Requests: 1,234    Duration: 00:15:32    │
│                                                                 │
├─────────────────────────────────────────────────────────────────┤
│  Traffic Rate                                                   │
│  ┌─────────────────────────────────────────────────────────┐   │
│  │  [========================================] 60 req/min   │   │
│  └─────────────────────────────────────────────────────────┘   │
│                                                                 │
├─────────────────────────────────────────────────────────────────┤
│  Scenario Mix                                          [Edit]   │
│  ┌─────────────────────────────────────────────────────────┐   │
│  │  ████████████████████░░░░░░░░░░  Success (70%)          │   │
│  │  ████░░░░░░░░░░░░░░░░░░░░░░░░░░  Slow (10%)             │   │
│  │  ███░░░░░░░░░░░░░░░░░░░░░░░░░░░  Errors (10%)           │   │
│  │  ███░░░░░░░░░░░░░░░░░░░░░░░░░░░  Quota (10%)            │   │
│  └─────────────────────────────────────────────────────────┘   │
│                                                                 │
├─────────────────────────────────────────────────────────────────┤
│  Scenario Details                                               │
│  ┌─────────────────────────────────────────────────────────┐   │
│  │  ☑ Fast Success      (50-200ms, 100-500 tokens)   40%   │   │
│  │  ☑ Normal Success    (200-800ms, 500-2000 tokens) 30%   │   │
│  │  ☑ Slow Requests     (1-3s, 1000-4000 tokens)     10%   │   │
│  │  ☑ Rate Limit Error  (429)                        5%    │   │
│  │  ☑ Server Error      (500)                        5%    │   │
│  │  ☑ RPM Quota         (exceeded)                   5%    │   │
│  │  ☑ TPM Quota         (exceeded)                   5%    │   │
│  │  ☐ Auth Error        (401)                        0%    │   │
│  └─────────────────────────────────────────────────────────┘   │
│                                                                 │
│  [Send Test Request]  [Apply Changes]  [Reset to Default]       │
└─────────────────────────────────────────────────────────────────┘
```

### React 组件结构

```typescript
// components/SyntheticTraffic/
├── SyntheticTrafficPanel.tsx    // 主面板
├── StatusIndicator.tsx          // 运行状态指示器
├── TrafficRateSlider.tsx        // 流量速率滑块
├── ScenarioMixChart.tsx         // 场景分布饼图
├── ScenarioList.tsx             // 场景列表 (可编辑权重)
├── TestRequestButton.tsx        // 测试请求按钮
└── hooks/
    ├── useSyntheticConfig.ts    // 配置管理 hook
    └── useSyntheticStatus.ts    // 状态轮询 hook
```

---

## 验证与测试

### 指标验证流程

1. **启动合成流量**: `POST /api/synthetic/start`
2. **等待一段时间**: 让流量生成运行
3. **获取指标快照**: `GET /metrics`
4. **验证指标正确性**: 检查各指标是否符合预期

### 验证规则

```rust
impl SyntheticRunner {
    fn validate_metrics(&self, metrics: &MetricsSnapshot) -> ValidationResult {
        let config = &self.config;
        let mut errors = vec![];

        // 1. 成功率应该符合配置
        let expected_success_rate = config.success_weight();
        let actual_success_rate = metrics.success_rate();
        if (expected_success_rate - actual_success_rate).abs() > 0.1 {
            errors.push(format!(
                "Success rate: expected ~{:.0}%, got {:.0}%",
                expected_success_rate * 100.0,
                actual_success_rate * 100.0
            ));
        }

        // 2. 请求数应该符合速率
        let expected_requests = config.requests_per_minute * duration_minutes;
        let actual_requests = metrics.total_requests();
        if (expected_requests as f64 - actual_requests as f64).abs() / expected_requests as f64 > 0.2 {
            errors.push(format!(
                "Request count: expected ~{}, got {}",
                expected_requests, actual_requests
            ));
        }

        // 3. 错误类型分布应该符合配置
        for (error_type, expected_weight) in config.error_weights() {
            let actual_weight = metrics.error_rate(error_type);
            if (expected_weight - actual_weight).abs() > 0.05 {
                errors.push(format!(
                    "Error type {}: expected ~{:.0}%, got {:.0}%",
                    error_type, expected_weight * 100.0, actual_weight * 100.0
                ));
            }
        }

        ValidationResult {
            success: errors.is_empty(),
            errors
        }
    }
}
```

### Smoke Test 脚本

```bash
#!/bin/bash
# scripts/smoke-test-metrics.sh

set -e

echo "=== Metrics Smoke Test ==="

# 1. 获取初始指标
echo "Capturing initial metrics..."
BEFORE=$(curl -s http://localhost:9090/metrics)

# 2. 启动合成流量
echo "Starting synthetic traffic..."
curl -s -X POST http://localhost:3002/api/synthetic/start \
  -H "Authorization: Bearer $TOKEN" \
  -H "Content-Type: application/json"

# 3. 等待一分钟
echo "Waiting 60 seconds..."
sleep 60

# 4. 停止合成流量
echo "Stopping synthetic traffic..."
curl -s -X POST http://localhost:3002/api/synthetic/stop \
  -H "Authorization: Bearer $TOKEN"

# 5. 获取最终指标
echo "Capturing final metrics..."
AFTER=$(curl -s http://localhost:9090/metrics)

# 6. 验证指标变化
echo "Validating metrics..."

# 检查请求计数增加
BEFORE_REQUESTS=$(echo "$BEFORE" | grep 'orthic_gateway_requests_total{' | awk '{sum+=$2} END {print sum}')
AFTER_REQUESTS=$(echo "$AFTER" | grep 'orthic_gateway_requests_total{' | awk '{sum+=$2} END {print sum}')

if [ "$AFTER_REQUESTS" -gt "$BEFORE_REQUESTS" ]; then
  echo "✓ orthic_gateway_requests_total increased: $BEFORE_REQUESTS → $AFTER_REQUESTS"
else
  echo "✗ orthic_gateway_requests_total did not increase"
  exit 1
fi

# 检查 token 计数
BEFORE_TOKENS=$(echo "$BEFORE" | grep 'orthic_request_tokens_' | awk '{sum+=$2} END {print sum}')
AFTER_TOKENS=$(echo "$AFTER" | grep 'orthic_request_tokens_' | awk '{sum+=$2} END {print sum}')

if [ "$AFTER_TOKENS" -gt "$BEFORE_TOKENS" ]; then
  echo "✓ Token counters increased: $BEFORE_TOKENS → $AFTER_TOKENS"
else
  echo "✗ Token counters did not increase"
  exit 1
fi

echo ""
echo "=== Smoke Test Passed ==="
```

### 集成测试

```rust
#[tokio::test]
async fn test_synthetic_traffic_records_metrics() {
    // Setup
    let app = TestApp::spawn().await;

    // Configure synthetic traffic
    app.configure_synthetic(SyntheticConfig {
        requests_per_minute: 60,
        scenarios: vec![
            ScenarioConfig {
                scenario_id: "scn_success_fast".into(),
                weight: 1.0,
                overrides: None,
            }
        ],
    }).await;

    // Get metrics before
    let before = app.get_metrics().await;
    let before_requests = before.get_counter("orthic_gateway_requests_total");

    // Start synthetic traffic
    app.start_synthetic().await;

    // Wait for some requests
    tokio::time::sleep(Duration::from_secs(10)).await;

    // Stop
    app.stop_synthetic().await;

    // Get metrics after
    let after = app.get_metrics().await;
    let after_requests = after.get_counter("orthic_gateway_requests_total");

    // Validate
    assert!(after_requests > before_requests,
        "Requests should increase: {} -> {}", before_requests, after_requests);

    // Should have ~10 requests (60/min * 10sec / 60sec = 10)
    let delta = after_requests - before_requests;
    assert!(delta >= 8 && delta <= 12,
        "Expected ~10 requests, got {}", delta);
}
```

---

## 附录

### A. 完整指标列表 (42 个派生指标)

| # | 指标 | 类别 | 维度 |
|---|------|------|------|
| 1 | 总请求数 | Overview | Platform |
| 2 | 请求速率 (QPS) | Overview | Platform |
| 3 | 总成功率 | Overview | Platform |
| 4 | P50 延迟 | Overview | Platform |
| 5 | P99 延迟 | Overview | Platform |
| 6 | 总 Token 数 | Overview | Platform |
| 7 | 总成本 | Overview | Platform |
| 8 | 活跃连接数 | Overview | Platform |
| 9 | Route 请求数 | Routes | route_name |
| 10 | Route 成功率 | Routes | route_name |
| 11 | Route P99 延迟 | Routes | route_name |
| 12 | Route Token 数 | Routes | route_name |
| 13 | Route 成本 | Routes | route_name |
| 14 | Route 错误分布 | Routes | route_name, error_type |
| 15 | Route 配额使用率 | Routes | route_name |
| 16 | Route 流式请求比例 | Routes | route_name |
| 17 | API Key 请求数 | API Keys | api_key_name |
| 18 | API Key 成功率 | API Keys | api_key_name |
| 19 | API Key P99 延迟 | API Keys | api_key_name |
| 20 | API Key Token 数 | API Keys | api_key_name |
| 21 | API Key 成本 | API Keys | api_key_name |
| 22 | API Key 配额使用率 | API Keys | api_key_name |
| 23 | API Key 超限次数 | API Keys | api_key_name |
| 24 | 活跃 API Key 数 | API Keys | - |
| 25 | Provider 请求数 | Providers | provider |
| 26 | Provider 成功率 | Providers | provider |
| 27 | Provider P99 延迟 | Providers | provider |
| 28 | Provider 错误率 | Providers | provider |
| 29 | Provider 错误分布 | Providers | provider, error_type |
| 30 | Model 请求分布 | Providers | provider, model |
| 31 | Model 成本 | Providers | provider, model |
| 32 | Provider 可用性 | Providers | provider |
| 33 | 总错误数 | Errors | - |
| 34 | 错误率趋势 | Errors | - |
| 35 | 错误类型分布 | Errors | error_type |
| 36 | Timeout 错误数 | Errors | error_type=timeout |
| 37 | Rate Limit 错误数 | Errors | error_type=rate_limit |
| 38 | Auth 错误数 | Errors | error_type=auth |
| 39 | 日成本 | Costs | - |
| 40 | 成本趋势 | Costs | - |
| 41 | 信用余额 | Costs | organization_id |
| 42 | 平均 Token 单价 | Costs | - |

### B. 默认配置

```yaml
# 推荐的生产环境默认配置
synthetic_traffic:
  enabled: false  # 默认关闭，需要手动启用
  requests_per_minute: 10  # 低频率避免干扰真实流量

  scenarios:
    - scenario_id: scn_success_fast
      weight: 0.4
    - scenario_id: scn_success_normal
      weight: 0.4
    - scenario_id: scn_success_slow
      weight: 0.1
    - scenario_id: scn_error_server
      weight: 0.05
    - scenario_id: scn_quota_rpm
      weight: 0.05
```

### C. Grafana Dashboard 查询示例

```promql
# 总请求速率
rate(orthic_gateway_requests_total[5m])

# 成功率
sum(rate(orthic_gateway_requests_total{status="success"}[5m]))
/ sum(rate(orthic_gateway_requests_total[5m]))

# P99 延迟
histogram_quantile(0.99,
  sum(rate(orthic_gateway_request_duration_seconds_bucket[5m])) by (le, provider)
)

# Token 消耗速率 (按 provider)
sum(rate(orthic_request_tokens_output[5m])) by (provider)

# 错误率 (按类型)
sum(rate(orthic_gateway_provider_errors_total[5m])) by (error_type)

# 配额使用率
orthic_gateway_quota_usage{route_id="rt_xxx"}

# 每 Route 成本
sum by (route_name)(increase(orthic_gateway_cost_total[24h]))

# Provider 可用性
1 - (
  sum by (provider)(rate(orthic_gateway_provider_errors_total[5m]))
  / sum by (provider)(rate(orthic_provider_requests_total[5m]))
)
```

### D. OpenTelemetry 集成

指标同时支持 OpenTelemetry 导出：

```rust
// 初始化 OTel metrics exporter
use opentelemetry::metrics::MeterProvider;
use opentelemetry_otlp::WithExportConfig;

let exporter = opentelemetry_otlp::new_exporter()
    .tonic()
    .with_endpoint("http://otel-collector:4317");

let provider = opentelemetry_otlp::new_pipeline()
    .metrics(opentelemetry_sdk::runtime::Tokio)
    .with_exporter(exporter)
    .build()?;
```

### E. 参考资料

- [OpenTelemetry GenAI Semantic Conventions](https://opentelemetry.io/docs/specs/semconv/gen-ai/)
- [Prometheus Best Practices](https://prometheus.io/docs/practices/naming/)
- [Portkey Observability](https://portkey.ai/docs/product/observability)
- [Helicone Metrics](https://docs.helicone.ai/)
