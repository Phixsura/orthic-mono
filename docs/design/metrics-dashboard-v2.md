# Metrics Dashboard V2 设计方案

> **Status**: Draft
> **Author**: Claude & Team
> **Date**: 2025-01-12
> **Version**: 1.0

---

## 一、背景与目标

### 1.1 现状问题

1. **数据源分散**: 多个 API 端点 (`/usage/overview`, `/usage/by-model`, `/usage/by-route` 等)
2. **组件重复**: 各 Tab 独立实现，逻辑重复
3. **扩展困难**: 新增指标需要修改前后端代码
4. **Explorer 受限**: 无法自由组合指标和维度

### 1.2 设计目标

1. **数据源收敛**: 单一 API 端点，类 Prometheus 查询模型
2. **组件复用**: 配置驱动，通用组件
3. **易扩展**: 新增指标只需定义 metric + labels
4. **Explorer 自由**: 任意组合指标、维度、可视化

---

## 二、技术选型

| 层级 | 技术选型 | 说明 |
|------|----------|------|
| 前端组件 | [Tremor React](https://tremor.so/) | Dashboard 专用组件库 |
| 状态管理 | React Query | 数据获取与缓存 |
| 样式 | Tailwind CSS v4 | 与 Tremor 配套 |
| 后端 | Rust + Axum | 现有技术栈 |
| **指标存储** | **VictoriaMetrics** | Prometheus 兼容时序数据库 |
| 业务存储 | PostgreSQL | 配置、日志等业务数据 |

### 2.1 VictoriaMetrics 选型理由

| 特性 | 说明 |
|------|------|
| Prometheus 兼容 | 支持 PromQL/MetricsQL，生态成熟 |
| 高压缩率 | 比 Prometheus 节省 7-10x 存储 |
| 高性能 | 单节点可处理百万级时序 |
| 长期存储 | 支持任意保留期，无需分层存储 |
| 运维简单 | 单二进制，无外部依赖 |

---

## 三、指标数据模型

### 3.1 指标命名规范

```
┌─────────────────────────────────────────────────────────────────────────────────────┐
│                              命名规范                                                │
├─────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                     │
│  前缀:       orthic_gateway_                                                        │
│                                                                                     │
│  模块分类:                                                                          │
│  ├─ orthic_gateway_requests_*           核心请求                                    │
│  ├─ orthic_gateway_tokens_*             Token 统计                                  │
│  ├─ orthic_gateway_cost_*               成本统计                                    │
│  ├─ orthic_gateway_api_key_*            API Key 维度                                │
│  ├─ orthic_gateway_security_*           安全检查                                    │
│  ├─ orthic_gateway_guardrails_*         内容安全                                    │
│  ├─ orthic_gateway_prompt_*             Prompt 工程                                 │
│  ├─ orthic_gateway_transform_*          格式转换                                    │
│  ├─ orthic_gateway_cache_*              缓存                                        │
│  ├─ orthic_gateway_quota_*              配额                                        │
│  ├─ orthic_gateway_budget_*             预算                                        │
│  ├─ orthic_gateway_concurrency_*        并发控制                                    │
│  ├─ orthic_gateway_route_*              路由匹配                                    │
│  ├─ orthic_gateway_routing_*            路由决策                                    │
│  ├─ orthic_gateway_fallbacks_*          Fallback                                   │
│  ├─ orthic_gateway_retries_*            重试                                        │
│  ├─ orthic_gateway_provider_*           Provider (全局)                             │
│  ├─ orthic_gateway_logging_*            日志                                        │
│  └─ orthic_gateway_active_*             系统状态                                    │
│                                                                                     │
│  后缀:                                                                              │
│  ├─ _total                              Counter (累计值)                            │
│  ├─ _seconds / _ms                      时间 (Histogram)                            │
│  ├─ _micro_cents                        金额 (避免浮点)                              │
│  └─ (无后缀)                            Gauge (当前值)                               │
│                                                                                     │
└─────────────────────────────────────────────────────────────────────────────────────┘
```

### 3.2 指标目录 (Metrics Catalog)

```yaml
metrics:
  # ============================================================================
  # 1. 核心请求指标
  # ============================================================================

  - name: orthic_gateway_requests_total
    type: counter
    description: Total requests processed
    labels:
      - org_id
      - workspace_id
      - route_id
      - provider
      - model
      - status              # success, error
      - error_type          # none, rate_limit, timeout, auth_error, upstream_error, quota_exceeded, guardrail_blocked
      - streaming           # true, false

  - name: orthic_gateway_request_duration_histogram
    type: histogram
    unit: seconds
    description: End-to-end request latency
    buckets: [0.05, 0.1, 0.25, 0.5, 1, 2.5, 5, 10, 30]
    labels:
      - org_id
      - workspace_id
      - route_id
      - provider
      - model
      - streaming

  - name: orthic_gateway_tokens_total
    type: counter
    description: Tokens processed
    labels:
      - org_id
      - workspace_id
      - route_id
      - provider
      - model
      - direction           # input, output

  - name: orthic_gateway_cost_micro_cents_total
    type: counter
    description: Cost in micro-cents
    labels:
      - org_id
      - workspace_id
      - route_id
      - provider
      - model

  - name: orthic_gateway_time_to_first_token_histogram
    type: histogram
    unit: seconds
    description: Time to first token (streaming)
    buckets: [0.05, 0.1, 0.25, 0.5, 1, 2, 5]
    labels:
      - org_id
      - workspace_id
      - route_id
      - provider
      - model

  # ============================================================================
  # 2. API Key 指标
  # ============================================================================

  - name: orthic_gateway_api_key_requests_total
    type: counter
    description: Requests per API key
    labels:
      - org_id
      - workspace_id
      - api_key_id
      - status

  - name: orthic_gateway_api_key_tokens_total
    type: counter
    description: Tokens per API key
    labels:
      - org_id
      - workspace_id
      - api_key_id
      - direction

  - name: orthic_gateway_api_key_cost_micro_cents_total
    type: counter
    description: Cost per API key
    labels:
      - org_id
      - workspace_id
      - api_key_id

  # ============================================================================
  # 3. Security 指标
  # ============================================================================

  - name: orthic_gateway_security_checks_total
    type: counter
    description: Security check results
    labels:
      - org_id
      - workspace_id
      - route_id
      - check_type          # signature, ip_allowlist
      - result              # passed, failed
      - failure_reason      # timestamp_expired, nonce_reused, signature_mismatch, ip_denied, none

  # ============================================================================
  # 4. Guardrails 指标
  # ============================================================================

  - name: orthic_gateway_guardrails_total
    type: counter
    description: Guardrail check results
    labels:
      - org_id
      - workspace_id
      - route_id
      - stage               # input, output
      - guard_type          # pii, injection, sensitive_words, moderation, custom
      - guard_name
      - action              # block, mask, log_only, passthrough
      - result              # triggered, passed

  - name: orthic_gateway_guardrails_duration_histogram
    type: histogram
    unit: seconds
    description: Guardrail check latency
    buckets: [0.001, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5]
    labels:
      - org_id
      - workspace_id
      - route_id
      - stage
      - guard_type

  # ============================================================================
  # 5. Prompt Engineering 指标
  # ============================================================================

  - name: orthic_gateway_prompt_operations_total
    type: counter
    description: Prompt engineering operations
    labels:
      - org_id
      - workspace_id
      - route_id
      - operation           # system_prompt_prepend, system_prompt_replace, system_prompt_merge,
                            # user_override_blocked, injection_blocked, variable_inject, example_inject

  - name: orthic_gateway_prompt_tokens_injected_total
    type: counter
    description: Tokens added by prompt engineering
    labels:
      - org_id
      - workspace_id
      - route_id
      - source              # system_prompt, variables, examples

  # ============================================================================
  # 6. Transform 指标
  # ============================================================================

  - name: orthic_gateway_transform_operations_total
    type: counter
    description: Transform operations
    labels:
      - org_id
      - workspace_id
      - route_id
      - stage               # request, response
      - operation           # param_override, param_constrain, message_truncate,
                            # role_filter, normalize, field_filter, jsonata

  - name: orthic_gateway_message_truncation_total
    type: counter
    description: Message truncation events
    labels:
      - org_id
      - workspace_id
      - route_id
      - reason              # max_messages, max_content_length, max_total_length
      - strategy            # tail, head, middle

  # ============================================================================
  # 7. Cache 指标
  # ============================================================================

  - name: orthic_gateway_cache_operations_total
    type: counter
    description: Cache operations
    labels:
      - org_id
      - workspace_id
      - route_id
      - cache_type          # exact, semantic
      - operation           # hit, miss, write, evict, exclude

  - name: orthic_gateway_cache_similarity_histogram
    type: histogram
    unit: ratio
    description: Semantic cache similarity ratio distribution (0-1)
    buckets: [0.7, 0.75, 0.8, 0.85, 0.9, 0.92, 0.95, 0.98, 1.0]
    labels:
      - org_id
      - workspace_id
      - route_id
      - result              # hit, miss

  - name: orthic_gateway_cache_tokens_saved_total
    type: counter
    description: Tokens saved by cache
    labels:
      - org_id
      - workspace_id
      - route_id
      - cache_type
      - direction

  - name: orthic_gateway_cache_cost_saved_micro_cents_total
    type: counter
    description: Cost saved by cache
    labels:
      - org_id
      - workspace_id
      - route_id
      - cache_type

  # ============================================================================
  # 8. Quota 指标
  # ============================================================================

  - name: orthic_gateway_quota_remaining_gauge
    type: gauge
    description: Remaining quota (workspace level)
    labels:
      - org_id
      - workspace_id
      - quota_type          # rpm, tpm, rpd, tpd

  - name: orthic_gateway_quota_limit_gauge
    type: gauge
    description: Quota limit
    labels:
      - org_id
      - workspace_id
      - quota_type

  - name: orthic_gateway_quota_exceeded_total
    type: counter
    description: Quota exceeded events
    labels:
      - org_id
      - workspace_id
      - quota_type

  - name: orthic_gateway_budget_used_gauge
    type: gauge
    unit: micro_cents
    description: Current budget usage
    labels:
      - org_id
      - workspace_id
      - budget_type         # daily, monthly

  - name: orthic_gateway_budget_limit_gauge
    type: gauge
    unit: micro_cents
    description: Budget limit
    labels:
      - org_id
      - workspace_id
      - budget_type

  - name: orthic_gateway_budget_alert_triggered_total
    type: counter
    description: Budget alert triggers
    labels:
      - org_id
      - workspace_id
      - budget_type
      - threshold           # 0.8, 1.0

  - name: orthic_gateway_api_key_quota_remaining_gauge
    type: gauge
    description: Remaining quota (API key level)
    labels:
      - org_id
      - workspace_id
      - api_key_id
      - quota_type

  - name: orthic_gateway_concurrency_current_gauge
    type: gauge
    description: Current concurrent requests
    labels:
      - org_id
      - workspace_id
      - route_id

  - name: orthic_gateway_concurrency_queue_size_gauge
    type: gauge
    description: Current queue size
    labels:
      - org_id
      - workspace_id
      - route_id

  - name: orthic_gateway_concurrency_queue_timeout_total
    type: counter
    description: Queue timeout events
    labels:
      - org_id
      - workspace_id
      - route_id

  # ============================================================================
  # 9. Routing 指标
  # ============================================================================

  - name: orthic_gateway_route_matches_total
    type: counter
    description: Route match count
    labels:
      - org_id
      - workspace_id
      - route_id

  - name: orthic_gateway_routing_decisions_total
    type: counter
    description: Routing strategy decisions
    labels:
      - org_id
      - workspace_id
      - route_id
      - strategy            # single, fallback, weighted, round_robin, semantic, smart
      - selected_provider
      - selected_model
      - selection_reason    # primary, fallback, weight, semantic_match, cost_optimized, latency_optimized

  - name: orthic_gateway_semantic_routing_matches_total
    type: counter
    description: Semantic routing intent matches
    labels:
      - org_id
      - workspace_id
      - route_id
      - intent
      - target_provider
      - target_model

  - name: orthic_gateway_smart_routing_score_gauge
    type: gauge
    description: Smart routing candidate score
    labels:
      - org_id
      - workspace_id
      - route_id
      - candidate_provider
      - candidate_model
      - score_type          # cost, latency, quality, overall

  - name: orthic_gateway_fallbacks_total
    type: counter
    description: Fallback events
    labels:
      - org_id
      - workspace_id
      - route_id
      - from_provider
      - to_provider
      - reason              # rate_limit, timeout, error, unhealthy

  - name: orthic_gateway_retries_total
    type: counter
    description: Retry attempts
    labels:
      - org_id
      - workspace_id
      - route_id
      - provider
      - attempt             # 1, 2, 3
      - reason              # rate_limit, timeout, 5xx

  # ============================================================================
  # 10. Provider 指标 (全局视角)
  # ============================================================================

  - name: orthic_gateway_provider_requests_total
    type: counter
    description: Provider upstream requests
    labels:
      - provider
      - model
      - status
      - status_code         # 200, 400, 429, 500, 503

  - name: orthic_gateway_provider_duration_histogram
    type: histogram
    unit: seconds
    description: Provider latency
    buckets: [0.05, 0.1, 0.25, 0.5, 1, 2.5, 5, 10, 30]
    labels:
      - provider
      - model

  - name: orthic_gateway_provider_up_gauge
    type: gauge
    description: Provider health status (1=up, 0=down)
    labels:
      - provider

  - name: orthic_gateway_provider_rate_limit_remaining_gauge
    type: gauge
    description: Provider rate limit remaining
    labels:
      - provider
      - limit_type          # rpm, tpm

  # ============================================================================
  # 11. Logging 指标
  # ============================================================================

  - name: orthic_gateway_logging_sampled_total
    type: counter
    description: Logging sampling decisions
    labels:
      - org_id
      - workspace_id
      - route_id
      - decision            # logged, dropped
      - rule                # error, slow, high_cost, default

  - name: orthic_gateway_logging_redacted_total
    type: counter
    description: Redaction events
    labels:
      - org_id
      - workspace_id
      - route_id
      - field_type          # api_key, pii, custom_pattern

  # ============================================================================
  # 12. 系统指标
  # ============================================================================

  - name: orthic_gateway_active_requests_gauge
    type: gauge
    description: In-flight requests
    labels:
      - org_id
      - workspace_id
      - provider

  - name: orthic_gateway_active_connections_gauge
    type: gauge
    description: Active connections to providers
    labels:
      - provider
```

### 3.3 标签定义

| Label | 类型 | 描述 | 示例值 |
|-------|------|------|--------|
| `org_id` | string | 组织 ID | `org_abc123` |
| `workspace_id` | string | 工作空间 ID | `ws_xyz789` |
| `route_id` | string | 路由 ID | `rt_abc123` |
| `api_key_id` | string | API Key ID | `ak_xyz789` |
| `provider` | string | LLM 提供商 | `openai`, `anthropic`, `google`, `deepseek` |
| `model` | string | 模型名称 | `gpt-4o`, `claude-3-5-sonnet-20241022` |
| `status` | enum | 请求状态 | `success`, `error` |
| `status_code` | int | HTTP 状态码 | `200`, `400`, `429`, `500`, `503` |
| `error_type` | enum | 错误类型 | `none`, `rate_limit`, `timeout`, `auth_error`, `upstream_error`, `quota_exceeded`, `guardrail_blocked` |
| `direction` | enum | Token 方向 | `input`, `output` |
| `streaming` | bool | 是否流式 | `true`, `false` |
| `quota_type` | enum | 配额类型 | `rpm`, `tpm`, `rpd`, `tpd` |
| `budget_type` | enum | 预算类型 | `daily`, `monthly` |
| `cache_type` | enum | 缓存类型 | `exact`, `semantic` |
| `stage` | enum | 处理阶段 | `input`, `output`, `request`, `response` |
| `guard_type` | enum | 守护类型 | `pii`, `injection`, `sensitive_words`, `moderation`, `custom` |
| `check_type` | enum | 检查类型 | `signature`, `ip_allowlist` |
| `strategy` | enum | 路由策略 | `single`, `fallback`, `weighted`, `round_robin`, `semantic`, `smart` |
| `operation` | string | 操作类型 | 根据上下文变化 |
| `reason` | string | 原因 | 根据上下文变化 |

### 3.4 指标统计

| 分类 | Counter | Histogram | Gauge | 总计 |
|------|---------|-----------|-------|------|
| 1. 核心请求 | 3 | 2 | 0 | 5 |
| 2. API Key | 3 | 0 | 0 | 3 |
| 3. Security | 1 | 0 | 0 | 1 |
| 4. Guardrails | 1 | 1 | 0 | 2 |
| 5. Prompt | 2 | 0 | 0 | 2 |
| 6. Transform | 2 | 0 | 0 | 2 |
| 7. Cache | 3 | 1 | 0 | 4 |
| 8. Quota | 4 | 0 | 6 | 10 |
| 9. Routing | 5 | 0 | 1 | 6 |
| 10. Provider | 1 | 1 | 2 | 4 |
| 11. Logging | 2 | 0 | 0 | 2 |
| 12. 系统 | 0 | 0 | 2 | 2 |
| **总计** | **27** | **5** | **11** | **43** |

### 3.5 VictoriaMetrics 智能查询架构

#### 3.5.1 概述

后端需要根据指标类型智能生成正确的 PromQL，而不是简单透传。不同指标类型需要不同的查询方式：

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                        智能查询构建流程                                       │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│   Frontend Request                                                          │
│   ┌─────────────────────────────────────────────────────────────┐          │
│   │ {                                                           │          │
│   │   metric: "orthic_gateway_request_duration_seconds",        │          │
│   │   aggregation: "p99",                                       │          │
│   │   group_by: ["provider"],                                   │          │
│   │   time_range: { start: "now-1h", end: "now" },              │          │
│   │   step: "1m"                                                │          │
│   │ }                                                           │          │
│   └─────────────────────────────────────────────────────────────┘          │
│                              │                                              │
│                              ▼                                              │
│   ┌─────────────────────────────────────────────────────────────┐          │
│   │              1. 指标类型识别                                  │          │
│   │                                                             │          │
│   │   • 查询指标注册表 → type: histogram                         │          │
│   │   • 或通过命名规范推断: _seconds → histogram                  │          │
│   └─────────────────────────────────────────────────────────────┘          │
│                              │                                              │
│                              ▼                                              │
│   ┌─────────────────────────────────────────────────────────────┐          │
│   │              2. 计算 Rate Interval                           │          │
│   │                                                             │          │
│   │   rate_interval = max(4 * scrape_interval, step)            │          │
│   │                 = max(4 * 15s, 1m)                          │          │
│   │                 = max(60s, 60s) = 1m                        │          │
│   └─────────────────────────────────────────────────────────────┘          │
│                              │                                              │
│                              ▼                                              │
│   ┌─────────────────────────────────────────────────────────────┐          │
│   │              3. 生成 PromQL                                  │          │
│   │                                                             │          │
│   │   histogram_quantile(0.99,                                  │          │
│   │     sum by (provider, le) (                                 │          │
│   │       rate(orthic_gateway_request_duration_seconds_bucket   │          │
│   │         [1m])                                               │          │
│   │     )                                                       │          │
│   │   )                                                         │          │
│   └─────────────────────────────────────────────────────────────┘          │
│                              │                                              │
│                              ▼                                              │
│   ┌─────────────────────────────────────────────────────────────┐          │
│   │              4. 查询 VictoriaMetrics                         │          │
│   │                                                             │          │
│   │   GET /api/v1/query_range?query=...&start=...&end=...       │          │
│   └─────────────────────────────────────────────────────────────┘          │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

#### 3.5.2 指标类型枚举

```rust
/// Prometheus 指标类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MetricType {
    /// Counter: 只增不减，重启归零
    /// 查询方式: rate() 或 increase()
    Counter,

    /// Gauge: 可增可减，反映当前状态
    /// 查询方式: 直接聚合 (avg, max, min, sum)
    Gauge,

    /// Histogram: 数据分布，自动生成 _bucket/_count/_sum
    /// 查询方式: histogram_quantile(φ, rate(..._bucket[interval]))
    Histogram,

    /// Summary: 客户端预计算分位数
    /// 查询方式: 直接查 quantile 标签
    Summary,
}
```

#### 3.5.3 指标类型对照表

| 类型 | 值变化 | 查询时处理 | 典型场景 | 示例指标 |
|------|--------|-----------|---------|---------|
| **Counter** | 只增不减 | `rate()` / `increase()` | 累计计数 | `requests_total`, `tokens_total`, `cost_total` |
| **Gauge** | 可增可减 | 直接聚合 | 当前状态 | `active_connections`, `quota_remaining` |
| **Histogram** | Bucket 计数 | `histogram_quantile(rate(_bucket))` | 延迟分布 | `request_duration_seconds`, `ttft_seconds` |
| **Summary** | 预算分位数 | 直接查 quantile 标签 | 延迟（客户端计算） | 较少使用 |

#### 3.5.4 指标注册表

```rust
/// 指标元数据注册表
pub struct MetricRegistry {
    metrics: HashMap<String, MetricMetadata>,
}

#[derive(Debug, Clone)]
pub struct MetricMetadata {
    pub name: String,
    pub metric_type: MetricType,
    pub description: String,
    pub labels: Vec<String>,
    pub buckets: Option<Vec<f64>>,  // Histogram 专用
}

impl MetricRegistry {
    /// 从指标目录配置加载
    pub fn from_catalog() -> Self {
        let mut registry = Self::new();

        // Counter 类型
        registry.register(MetricMetadata {
            name: "orthic_gateway_requests_total".into(),
            metric_type: MetricType::Counter,
            description: "Total requests processed".into(),
            labels: vec!["org_id", "workspace_id", "route_id", "provider", "model", "status"].into_iter().map(String::from).collect(),
            buckets: None,
        });

        // Histogram 类型
        registry.register(MetricMetadata {
            name: "orthic_gateway_request_duration_seconds".into(),
            metric_type: MetricType::Histogram,
            description: "Request latency distribution".into(),
            labels: vec!["org_id", "workspace_id", "route_id", "provider", "model"].into_iter().map(String::from).collect(),
            buckets: Some(vec![0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0, 30.0]),
        });

        // Gauge 类型
        registry.register(MetricMetadata {
            name: "orthic_gateway_active_connections".into(),
            metric_type: MetricType::Gauge,
            description: "Current active connections".into(),
            labels: vec!["provider"].into_iter().map(String::from).collect(),
            buckets: None,
        });

        // ... 其他指标
        registry
    }

    /// 获取指标类型（优先注册表，其次命名规范推断）
    pub fn get_type(&self, metric_name: &str) -> MetricType {
        // 1. 查询注册表
        if let Some(meta) = self.metrics.get(metric_name) {
            return meta.metric_type;
        }

        // 2. 命名规范推断
        Self::infer_type_from_name(metric_name)
    }

    /// 从命名规范推断类型 (Prometheus 标准)
    fn infer_type_from_name(name: &str) -> MetricType {
        if name.ends_with("_total") {
            MetricType::Counter
        } else if name.ends_with("_bucket") || name.ends_with("_count") || name.ends_with("_sum") {
            MetricType::Histogram
        } else if name.ends_with("_seconds") || name.ends_with("_bytes") {
            // 可能是 Histogram 或 Gauge，默认 Histogram
            MetricType::Histogram
        } else if name.ends_with("_info") {
            MetricType::Gauge
        } else {
            // 默认 Gauge
            MetricType::Gauge
        }
    }
}
```

#### 3.5.5 智能 PromQL 生成

```rust
/// PromQL 查询构建器
pub struct PromQLBuilder {
    registry: Arc<MetricRegistry>,
    scrape_interval: Duration,  // 默认 15s
}

impl PromQLBuilder {
    /// 构建 PromQL 查询
    pub fn build(&self, req: &MetricsQueryRequest) -> Result<String, Error> {
        let metric_type = self.registry.get_type(&req.metric);
        let rate_interval = self.calculate_rate_interval(req.step.as_deref());

        match (metric_type, req.aggregation.as_str()) {
            // ==================== Counter ====================
            (MetricType::Counter, "rate") => {
                self.build_counter_rate(req, &rate_interval)
            }
            (MetricType::Counter, "increase") => {
                self.build_counter_increase(req, &rate_interval)
            }
            (MetricType::Counter, "sum" | "avg" | "max" | "min") => {
                // Counter 的聚合需要先 increase() 再聚合
                self.build_counter_aggregation(req, &rate_interval)
            }

            // ==================== Gauge ====================
            (MetricType::Gauge, agg @ ("sum" | "avg" | "max" | "min" | "count")) => {
                self.build_gauge_aggregation(req, agg)
            }
            (MetricType::Gauge, "rate") => {
                // Gauge 也可以算变化率
                self.build_gauge_rate(req, &rate_interval)
            }

            // ==================== Histogram ====================
            (MetricType::Histogram, agg @ ("p50" | "p90" | "p95" | "p99")) => {
                self.build_histogram_quantile(req, agg, &rate_interval)
            }
            (MetricType::Histogram, "avg") => {
                self.build_histogram_avg(req, &rate_interval)
            }

            // ==================== 其他 ====================
            (_, "count_distinct") => {
                self.build_count_distinct(req)
            }

            _ => Err(Error::UnsupportedAggregation(
                format!("{:?} + {}", metric_type, req.aggregation)
            )),
        }
    }

    /// 计算 rate interval (类似 Grafana 的 $__rate_interval)
    /// 确保至少覆盖 4 个抓取周期，避免数据间隙
    fn calculate_rate_interval(&self, step: Option<&str>) -> String {
        let step_secs = step
            .map(|s| Self::parse_duration(s))
            .unwrap_or(300); // 默认 5m

        let scrape_secs = self.scrape_interval.as_secs();

        // rate_interval = max(4 * scrape_interval, step)
        let interval_secs = std::cmp::max(4 * scrape_secs, step_secs);

        format!("{}s", interval_secs)
    }

    /// Counter rate 查询
    fn build_counter_rate(&self, req: &MetricsQueryRequest, rate_interval: &str) -> Result<String> {
        let base = self.build_selector(req);
        let rate_expr = format!("rate({}[{}])", base, rate_interval);

        Ok(self.apply_aggregation(&rate_expr, req.group_by.as_ref(), "sum"))
    }

    /// Counter increase 查询
    fn build_counter_increase(&self, req: &MetricsQueryRequest, rate_interval: &str) -> Result<String> {
        let base = self.build_selector(req);
        let increase_expr = format!("increase({}[{}])", base, rate_interval);

        Ok(self.apply_aggregation(&increase_expr, req.group_by.as_ref(), "sum"))
    }

    /// Counter 聚合查询 (sum/avg/max/min)
    fn build_counter_aggregation(&self, req: &MetricsQueryRequest, rate_interval: &str) -> Result<String> {
        let base = self.build_selector(req);
        let increase_expr = format!("increase({}[{}])", base, rate_interval);

        Ok(self.apply_aggregation(&increase_expr, req.group_by.as_ref(), &req.aggregation))
    }

    /// Gauge 聚合查询
    fn build_gauge_aggregation(&self, req: &MetricsQueryRequest, agg: &str) -> Result<String> {
        let base = self.build_selector(req);

        Ok(self.apply_aggregation(&base, req.group_by.as_ref(), agg))
    }

    /// Histogram 分位数查询 (关键！)
    fn build_histogram_quantile(&self, req: &MetricsQueryRequest, agg: &str, rate_interval: &str) -> Result<String> {
        let quantile = match agg {
            "p50" => 0.50,
            "p90" => 0.90,
            "p95" => 0.95,
            "p99" => 0.99,
            _ => return Err(Error::InvalidQuantile(agg.to_string())),
        };

        // 构建 _bucket 选择器
        let bucket_metric = format!("{}_bucket", req.metric);
        let bucket_selector = self.build_selector_with_metric(&bucket_metric, req);

        // rate(_bucket[interval])
        let rate_expr = format!("rate({}[{}])", bucket_selector, rate_interval);

        // sum by (le, ...group_by) (rate(...))
        let mut group_labels = vec!["le".to_string()];
        if let Some(ref group_by) = req.group_by {
            group_labels.extend(group_by.clone());
        }
        let sum_expr = format!("sum by ({}) ({})", group_labels.join(","), rate_expr);

        // histogram_quantile(φ, ...)
        Ok(format!("histogram_quantile({}, {})", quantile, sum_expr))
    }

    /// Histogram 平均值查询
    fn build_histogram_avg(&self, req: &MetricsQueryRequest, rate_interval: &str) -> Result<String> {
        let sum_metric = format!("{}_sum", req.metric);
        let count_metric = format!("{}_count", req.metric);

        let sum_selector = self.build_selector_with_metric(&sum_metric, req);
        let count_selector = self.build_selector_with_metric(&count_metric, req);

        let sum_rate = format!("rate({}[{}])", sum_selector, rate_interval);
        let count_rate = format!("rate({}[{}])", count_selector, rate_interval);

        let sum_agg = self.apply_aggregation(&sum_rate, req.group_by.as_ref(), "sum");
        let count_agg = self.apply_aggregation(&count_rate, req.group_by.as_ref(), "sum");

        Ok(format!("({}) / ({})", sum_agg, count_agg))
    }

    /// 构建标签选择器
    fn build_selector(&self, req: &MetricsQueryRequest) -> String {
        self.build_selector_with_metric(&req.metric, req)
    }

    fn build_selector_with_metric(&self, metric: &str, req: &MetricsQueryRequest) -> String {
        let mut selector = metric.to_string();

        if let Some(ref filters) = req.filters {
            let matchers: Vec<String> = filters
                .iter()
                .map(|(k, v)| match v {
                    FilterValue::Single(val) => format!("{}=\"{}\"", k, val),
                    FilterValue::Multiple(vals) => format!("{}=~\"{}\"", k, vals.join("|")),
                })
                .collect();

            if !matchers.is_empty() {
                selector = format!("{}{{{}}}", selector, matchers.join(","));
            }
        }

        selector
    }

    /// 应用聚合函数
    fn apply_aggregation(&self, expr: &str, group_by: Option<&Vec<String>>, agg: &str) -> String {
        match group_by {
            Some(labels) if !labels.is_empty() => {
                format!("{} by ({}) ({})", agg, labels.join(","), expr)
            }
            _ => format!("{}({})", agg, expr),
        }
    }

    /// 解析时间字符串为秒数
    fn parse_duration(s: &str) -> u64 {
        let len = s.len();
        if len < 2 {
            return 300;
        }

        let (num_str, unit) = s.split_at(len - 1);
        let num: u64 = num_str.parse().unwrap_or(5);

        match unit {
            "s" => num,
            "m" => num * 60,
            "h" => num * 3600,
            "d" => num * 86400,
            "w" => num * 604800,
            _ => 300,
        }
    }
}
```

#### 3.5.6 查询示例对照

| 场景 | 前端请求 | 生成的 PromQL |
|------|---------|--------------|
| **Counter rate** | `{metric: "requests_total", aggregation: "rate"}` | `rate(requests_total[1m])` |
| **Counter by provider** | `{metric: "requests_total", aggregation: "rate", group_by: ["provider"]}` | `sum by (provider) (rate(requests_total[1m]))` |
| **Counter increase** | `{metric: "requests_total", aggregation: "increase"}` | `sum(increase(requests_total[1m]))` |
| **Gauge avg** | `{metric: "active_connections", aggregation: "avg"}` | `avg(active_connections)` |
| **Gauge by provider** | `{metric: "active_connections", aggregation: "avg", group_by: ["provider"]}` | `avg by (provider) (active_connections)` |
| **Histogram p99** | `{metric: "request_duration_seconds", aggregation: "p99"}` | `histogram_quantile(0.99, sum by (le) (rate(request_duration_seconds_bucket[1m])))` |
| **Histogram p99 by provider** | `{metric: "request_duration_seconds", aggregation: "p99", group_by: ["provider"]}` | `histogram_quantile(0.99, sum by (le,provider) (rate(request_duration_seconds_bucket[1m])))` |
| **Histogram avg** | `{metric: "request_duration_seconds", aggregation: "avg"}` | `sum(rate(request_duration_seconds_sum[1m])) / sum(rate(request_duration_seconds_count[1m]))` |

#### 3.5.7 与 Grafana 对齐

本实现遵循 Grafana 的最佳实践：

| Grafana 特性 | 本实现 |
|-------------|--------|
| `$__rate_interval` | `calculate_rate_interval()` - `max(4 * scrape_interval, step)` |
| Histogram quantile 自动处理 | `build_histogram_quantile()` - 自动添加 `_bucket` 后缀 + `rate()` |
| Counter 自动 rate/increase | 根据聚合类型自动应用 |
| 时间范围变量 | 支持 `now-1h` 等相对时间格式 |

---

## 四、统一查询 API

### 4.1 端点

```
POST /api/admin/metrics/query
```

### 4.2 请求格式

```typescript
interface MetricsQueryRequest {
  // 指标名称 (必填)
  metric: string;

  // 聚合函数 (必填)
  aggregation:
    | 'sum'      // 求和
    | 'avg'      // 平均值
    | 'min'      // 最小值
    | 'max'      // 最大值
    | 'count'    // 计数
    | 'rate'     // 速率 (per second)
    | 'p50'      // 50分位
    | 'p90'      // 90分位
    | 'p95'      // 95分位
    | 'p99'      // 99分位
    | 'count_distinct';  // 去重计数

  // 去重字段 (count_distinct 时使用)
  distinct_by?: string;

  // 分组维度
  group_by?: string[];

  // 过滤条件 (label = value 或 label IN values)
  filters?: Record<string, string | string[]>;

  // 时间范围 (必填)
  time_range: {
    start: string;  // ISO 8601
    end: string;    // ISO 8601
  };

  // 时间粒度 (用于时序数据)
  step?: '1m' | '5m' | '15m' | '1h' | '6h' | '1d' | '1w';

  // 结果限制
  limit?: number;

  // 排序
  order_by?: 'value_asc' | 'value_desc' | 'label_asc' | 'label_desc';
}
```

### 4.3 响应格式

```typescript
interface MetricsQueryResponse {
  // 元信息
  meta: {
    metric: string;
    aggregation: string;
    group_by: string[];
    time_range: { start: string; end: string };
    step?: string;
    executed_at: string;
    duration_ms: number;
  };

  // 聚合结果 (非时序查询)
  result?: MetricResult[];

  // 时序结果 (有 step 时返回)
  series?: MetricSeries[];
}

interface MetricResult {
  labels: Record<string, string>;
  value: number;
}

interface MetricSeries {
  labels: Record<string, string>;
  values: Array<[timestamp: number, value: number]>;  // [毫秒时间戳, 值]
}
```

### 4.4 查询示例

#### 示例 1: 总请求数
```json
{
  "metric": "orthic_gateway_requests_total",
  "aggregation": "sum",
  "time_range": { "start": "2025-01-11T00:00:00Z", "end": "2025-01-12T00:00:00Z" }
}
```

响应:
```json
{
  "meta": { "metric": "orthic_gateway_requests_total", "aggregation": "sum" },
  "result": [{ "labels": {}, "value": 1234567 }]
}
```

#### 示例 2: QPS 按 Provider (时序)
```json
{
  "metric": "orthic_gateway_requests_total",
  "aggregation": "rate",
  "group_by": ["provider"],
  "time_range": { "start": "2025-01-11T00:00:00Z", "end": "2025-01-12T00:00:00Z" },
  "step": "1h"
}
```

响应:
```json
{
  "meta": { "metric": "orthic_gateway_requests_total", "aggregation": "rate", "group_by": ["provider"], "step": "1h" },
  "series": [
    { "labels": { "provider": "openai" }, "values": [[1736553600000, 12.5], [1736557200000, 13.2]] },
    { "labels": { "provider": "anthropic" }, "values": [[1736553600000, 8.3], [1736557200000, 9.1]] }
  ]
}
```

#### 示例 3: P99 延迟按 Provider
```json
{
  "metric": "orthic_gateway_request_duration_seconds",
  "aggregation": "p99",
  "group_by": ["provider"],
  "time_range": { "start": "2025-01-11T00:00:00Z", "end": "2025-01-12T00:00:00Z" },
  "step": "1h"
}
```

#### 示例 4: 错误按类型分布
```json
{
  "metric": "orthic_gateway_requests_total",
  "aggregation": "sum",
  "filters": { "status": "error" },
  "group_by": ["error_type"],
  "time_range": { "start": "2025-01-11T00:00:00Z", "end": "2025-01-12T00:00:00Z" }
}
```

#### 示例 5: 某 API Key 的 Token 使用
```json
{
  "metric": "orthic_gateway_api_key_tokens_total",
  "aggregation": "sum",
  "group_by": ["direction"],
  "filters": { "api_key_id": "ak_xyz789" },
  "time_range": { "start": "2025-01-11T00:00:00Z", "end": "2025-01-12T00:00:00Z" },
  "step": "1h"
}
```

#### 示例 6: 活跃 Provider 数量
```json
{
  "metric": "orthic_gateway_requests_total",
  "aggregation": "count_distinct",
  "distinct_by": "provider",
  "time_range": { "start": "2025-01-11T00:00:00Z", "end": "2025-01-12T00:00:00Z" }
}
```

#### 示例 7: 缓存命中率
```json
{
  "metric": "orthic_gateway_cache_operations_total",
  "aggregation": "sum",
  "group_by": ["operation"],
  "filters": { "cache_type": "semantic" },
  "time_range": { "start": "2025-01-11T00:00:00Z", "end": "2025-01-12T00:00:00Z" }
}
```

#### 示例 8: Fallback 事件按原因
```json
{
  "metric": "orthic_gateway_fallbacks_total",
  "aggregation": "sum",
  "group_by": ["reason", "from_provider", "to_provider"],
  "time_range": { "start": "2025-01-11T00:00:00Z", "end": "2025-01-12T00:00:00Z" }
}
```

#### 示例 9: Guardrail 触发统计
```json
{
  "metric": "orthic_gateway_guardrails_total",
  "aggregation": "sum",
  "filters": { "result": "triggered" },
  "group_by": ["guard_type", "action"],
  "time_range": { "start": "2025-01-11T00:00:00Z", "end": "2025-01-12T00:00:00Z" }
}
```

#### 示例 10: 预算使用情况
```json
{
  "metric": "orthic_gateway_budget_used_micro_cents",
  "aggregation": "latest",
  "filters": { "budget_type": "monthly" },
  "time_range": { "start": "2025-01-11T00:00:00Z", "end": "2025-01-12T00:00:00Z" }
}
```

---

## 4.5 批量查询 API

为提高 Dashboard 渲染效率，支持单次请求批量查询多个指标。

### 端点

```
POST /api/admin/metrics/batch
```

### 请求格式

```typescript
interface BatchMetricsQueryRequest {
  queries: {
    id: string;  // 查询标识，用于关联响应
    query: MetricsQueryRequest;
  }[];
  // 全局时间范围 (可被单个查询覆盖)
  default_time_range?: { start: string; end: string };
}
```

### 响应格式

```typescript
interface BatchMetricsQueryResponse {
  results: {
    id: string;
    response?: MetricsQueryResponse;
    error?: string;
  }[];
  meta: {
    total_queries: number;
    successful: number;
    failed: number;
    total_duration_ms: number;
  };
}
```

### 批量查询示例

```json
{
  "default_time_range": { "start": "2025-01-11T00:00:00Z", "end": "2025-01-12T00:00:00Z" },
  "queries": [
    {
      "id": "total_requests",
      "query": { "metric": "orthic_gateway_requests_total", "aggregation": "sum" }
    },
    {
      "id": "success_requests",
      "query": { "metric": "orthic_gateway_requests_total", "aggregation": "sum", "filters": { "status": "success" } }
    },
    {
      "id": "error_requests",
      "query": { "metric": "orthic_gateway_requests_total", "aggregation": "sum", "filters": { "status": "error" } }
    },
    {
      "id": "total_tokens",
      "query": { "metric": "orthic_gateway_tokens_total", "aggregation": "sum" }
    },
    {
      "id": "total_cost",
      "query": { "metric": "orthic_gateway_cost_micro_cents_total", "aggregation": "sum" }
    },
    {
      "id": "request_trend",
      "query": { "metric": "orthic_gateway_requests_total", "aggregation": "sum", "step": "1h" }
    }
  ]
}
```

---

## 4.6 派生指标计算

某些指标需要由前端计算 (如比率)，后端提供原始数据。

### 计算类型

| 类型 | 说明 | 计算方式 |
|------|------|----------|
| `ratio` | 比率 | `numerator / denominator * 100` |
| `rate` | 速率 | 后端直接支持 `aggregation: "rate"` |
| `percentile` | 分位数 | 后端直接支持 `aggregation: "p50/p90/p95/p99"` |

### 前端派生指标 Hook

```typescript
// src/hooks/useDerivedMetric.ts
import { useQueries } from '@tanstack/react-query';
import { metricsApi, MetricsQuery } from '@/api/metrics';

interface RatioDerivedConfig {
  type: 'ratio';
  numerator: { metric: string; filters?: Record<string, string | string[]> };
  denominator: { metric: string; filters?: Record<string, string | string[]> };
}

export function useDerivedMetric(
  config: RatioDerivedConfig,
  aggregation: string,
  timeRange: { start: string; end: string }
) {
  const results = useQueries({
    queries: [
      {
        queryKey: ['metrics', config.numerator, aggregation, timeRange],
        queryFn: () => metricsApi.query({
          metric: config.numerator.metric,
          aggregation,
          filters: config.numerator.filters,
          time_range: timeRange,
        }),
      },
      {
        queryKey: ['metrics', config.denominator, aggregation, timeRange],
        queryFn: () => metricsApi.query({
          metric: config.denominator.metric,
          aggregation,
          filters: config.denominator.filters,
          time_range: timeRange,
        }),
      },
    ],
  });

  const [numeratorResult, denominatorResult] = results;
  const isLoading = results.some(r => r.isLoading);

  const value = useMemo(() => {
    if (isLoading) return null;
    const num = numeratorResult.data?.result?.[0]?.value ?? 0;
    const den = denominatorResult.data?.result?.[0]?.value ?? 0;
    if (den === 0) return 0;
    return (num / den) * 100;
  }, [numeratorResult.data, denominatorResult.data, isLoading]);

  return { value, isLoading };
}

// 使用示例：Success Rate
const { value: successRate } = useDerivedMetric(
  {
    type: 'ratio',
    numerator: { metric: 'orthic_gateway_requests_total', filters: { status: 'success' } },
    denominator: { metric: 'orthic_gateway_requests_total' },
  },
  'sum',
  timeRange
);
```

---

## 4.7 完整 API 接口映射表

### 各 Tab 所需查询清单

| Tab | 指标卡片查询 | 时序图查询 | 分布图查询 |
|-----|-------------|-----------|-----------|
| **Overview** | requests_total (sum), tokens_total (sum), cost_total (sum), success_rate (derived) | requests_total (sum, step), tokens_total (sum, group by direction, step), duration (p90, step), cost_total (sum, step) | - |
| **Routes** | route_matches (count_distinct route_id), requests_total (sum), cache hit rate (derived), fallbacks_total (sum) | requests_total (sum, group by route_id, step), duration (p90, group by route_id, step) | requests_total (group by route_id), cost_total (group by route_id) |
| **API Keys** | api_key_requests (count_distinct api_key_id), api_key_requests (sum), api_key_tokens (sum), api_key_cost (sum) | api_key_requests (sum, group by api_key_id, step), api_key_tokens (sum, group by api_key_id, step) | api_key_requests (group by api_key_id), api_key_cost (group by api_key_id) |
| **Providers** | requests_total (count_distinct provider), requests_total (count_distinct model), requests_total (sum), cost_total (sum) | requests_total (rate, group by provider, step), duration (p50/p90/p95/p99, group by provider, step) | requests_total (group by provider), cost_total (group by provider), requests_total (group by model), cost_total (group by model) |
| **Errors** | requests_total (sum, status=error), error_rate (derived), requests_total (sum, error_type=rate_limit), requests_total (sum, error_type=upstream_error) | requests_total (sum, status=error, group by error_type, step), requests_total (sum, status=error, group by provider, step) | requests_total (status=error, group by error_type), requests_total (status=error, group by route_id) |
| **Costs** | cost_total (sum), cost_total (avg), cache_cost_saved (sum), budget_used (max) | cost_total (sum, step), cost_total (sum, group by provider, step) | cost_total (group by provider), cost_total (group by model), cost_total (group by route_id), api_key_cost (group by api_key_id) |
| **Cache** | cache hit rate (derived), cache_tokens_saved (sum), cache_cost_saved (sum), cache_operations (sum) | cache_operations (sum, group by operation, step), cache_operations (sum, group by cache_type, step) | cache_operations (group by operation), cache_operations (group by route_id, operation=hit) |
| **Guardrails** | guardrails_total (sum), guardrails_total (sum, result=triggered), guardrails_total (sum, action=block), guardrails_total (sum, action=mask) | guardrails_total (sum, group by result, step), guardrails_total (sum, result=triggered, group by guard_type, step) | guardrails_total (result=triggered, group by guard_type), guardrails_total (result=triggered, group by action) |

### Overview Tab 完整查询示例

```typescript
// 前端批量加载 Overview Tab
const overviewQueries: BatchMetricsQueryRequest = {
  default_time_range: timeRange,
  queries: [
    // 卡片
    { id: 'card_requests', query: { metric: 'orthic_gateway_requests_total', aggregation: 'sum' } },
    { id: 'card_success', query: { metric: 'orthic_gateway_requests_total', aggregation: 'sum', filters: { status: 'success' } } },
    { id: 'card_tokens', query: { metric: 'orthic_gateway_tokens_total', aggregation: 'sum' } },
    { id: 'card_cost', query: { metric: 'orthic_gateway_cost_micro_cents_total', aggregation: 'sum' } },
    // 时序
    { id: 'ts_requests', query: { metric: 'orthic_gateway_requests_total', aggregation: 'sum', step: '1h' } },
    { id: 'ts_tokens', query: { metric: 'orthic_gateway_tokens_total', aggregation: 'sum', group_by: ['direction'], step: '1h' } },
    { id: 'ts_latency', query: { metric: 'orthic_gateway_request_duration_seconds', aggregation: 'p90', step: '1h' } },
    { id: 'ts_cost', query: { metric: 'orthic_gateway_cost_micro_cents_total', aggregation: 'sum', step: '1h' } },
    // Sparkline (24h)
    { id: 'spark_requests', query: { metric: 'orthic_gateway_requests_total', aggregation: 'sum', step: '1h' } },
  ],
};
```

---

## 五、后端实现

### 5.1 数据采集

```
Gateway Request
     │
     ▼
┌─────────────────┐
│  Pipeline       │ ──► 采集: provider, model, route_id, api_key_id
│  Context        │ ──► 采集: latency, tokens_in, tokens_out, cost, status
└─────────────────┘
     │
     ▼
┌─────────────────┐
│  Metrics        │
│  Collector      │ ──► 写入 metrics_raw 表
└─────────────────┘
     │
     ▼
┌─────────────────┐
│  Aggregation    │
│  (定时任务)      │ ──► 预聚合到 metrics_hourly 表
└─────────────────┘
```

### 5.2 数据库 Schema

```sql
-- 原始指标数据 (短期保留)
CREATE TABLE metrics_raw (
    id BIGSERIAL PRIMARY KEY,
    time TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    metric_name TEXT NOT NULL,
    labels JSONB NOT NULL,
    value DOUBLE PRECISION NOT NULL,
    workspace_id VARCHAR(32) NOT NULL
);

CREATE INDEX idx_metrics_raw_time ON metrics_raw (time DESC);
CREATE INDEX idx_metrics_raw_metric ON metrics_raw (metric_name, time DESC);
CREATE INDEX idx_metrics_raw_workspace ON metrics_raw (workspace_id, time DESC);

-- 小时级预聚合 (长期保留)
CREATE TABLE metrics_hourly (
    id BIGSERIAL PRIMARY KEY,
    time_bucket TIMESTAMPTZ NOT NULL,
    metric_name TEXT NOT NULL,
    labels JSONB NOT NULL,
    workspace_id VARCHAR(32) NOT NULL,

    -- 聚合值
    count BIGINT NOT NULL DEFAULT 0,
    sum DOUBLE PRECISION NOT NULL DEFAULT 0,
    min DOUBLE PRECISION,
    max DOUBLE PRECISION,

    -- Histogram 桶 (用于延迟分位数)
    histogram_buckets JSONB,  -- {"0.05": 100, "0.1": 250, ...}

    UNIQUE (time_bucket, metric_name, labels, workspace_id)
);

CREATE INDEX idx_metrics_hourly_time ON metrics_hourly (time_bucket DESC);
CREATE INDEX idx_metrics_hourly_metric ON metrics_hourly (metric_name, time_bucket DESC);
CREATE INDEX idx_metrics_hourly_labels ON metrics_hourly USING GIN (labels);
```

### 5.3 查询服务

```rust
// crates/orthic-console/src/service/metrics.rs

pub struct MetricsService {
    pool: PgPool,
}

impl MetricsService {
    pub async fn query(&self, req: MetricsQueryRequest) -> Result<MetricsQueryResponse> {
        let sql = self.build_query_sql(&req)?;

        let start = Instant::now();
        let rows = sqlx::query(&sql)
            .bind(&req.time_range.start)
            .bind(&req.time_range.end)
            .fetch_all(&self.pool)
            .await?;
        let duration_ms = start.elapsed().as_millis() as u64;

        let response = if req.step.is_some() {
            // 时序查询
            let series = self.rows_to_series(rows, &req.group_by)?;
            MetricsQueryResponse {
                meta: self.build_meta(&req, duration_ms),
                result: None,
                series: Some(series),
            }
        } else {
            // 聚合查询
            let result = self.rows_to_result(rows, &req.group_by)?;
            MetricsQueryResponse {
                meta: self.build_meta(&req, duration_ms),
                result: Some(result),
                series: None,
            }
        };

        Ok(response)
    }

    fn build_query_sql(&self, req: &MetricsQueryRequest) -> Result<String> {
        let mut sql = String::new();

        // SELECT 子句
        let agg_expr = match req.aggregation.as_str() {
            "sum" => "SUM(sum)",
            "avg" => "SUM(sum) / NULLIF(SUM(count), 0)",
            "min" => "MIN(min)",
            "max" => "MAX(max)",
            "count" => "SUM(count)",
            "rate" => "SUM(count) / EXTRACT(EPOCH FROM (MAX(time_bucket) - MIN(time_bucket) + INTERVAL '1 hour'))",
            "p50" | "p90" | "p95" | "p99" => {
                // 需要从 histogram_buckets 计算分位数
                return self.build_percentile_query(req);
            }
            "count_distinct" => {
                let field = req.distinct_by.as_ref().ok_or("distinct_by required")?;
                &format!("COUNT(DISTINCT labels->'{}')", field)
            }
            _ => return Err(anyhow!("Unknown aggregation: {}", req.aggregation)),
        };

        if let Some(step) = &req.step {
            // 时序查询
            let bucket_sql = match step.as_str() {
                "1m" => "date_trunc('minute', time_bucket)",
                "5m" => "date_trunc('minute', time_bucket) - (EXTRACT(MINUTE FROM time_bucket)::int % 5) * INTERVAL '1 minute'",
                "15m" => "date_trunc('minute', time_bucket) - (EXTRACT(MINUTE FROM time_bucket)::int % 15) * INTERVAL '1 minute'",
                "1h" => "date_trunc('hour', time_bucket)",
                "6h" => "date_trunc('hour', time_bucket) - (EXTRACT(HOUR FROM time_bucket)::int % 6) * INTERVAL '1 hour'",
                "1d" => "date_trunc('day', time_bucket)",
                "1w" => "date_trunc('week', time_bucket)",
                _ => "date_trunc('hour', time_bucket)",
            };

            sql.push_str(&format!(
                "SELECT {} AS time_bucket, {} AS value",
                bucket_sql, agg_expr
            ));
        } else {
            sql.push_str(&format!("SELECT {} AS value", agg_expr));
        }

        // Group by labels
        if let Some(group_by) = &req.group_by {
            for label in group_by {
                sql.push_str(&format!(", labels->>'{}' AS {}", label, label));
            }
        }

        // FROM 子句
        sql.push_str(" FROM metrics_hourly");

        // WHERE 子句
        sql.push_str(" WHERE metric_name = $1");
        sql.push_str(" AND time_bucket >= $2 AND time_bucket < $3");
        sql.push_str(" AND workspace_id = $4");

        // Filters
        if let Some(filters) = &req.filters {
            for (label, value) in filters {
                match value {
                    FilterValue::Single(v) => {
                        sql.push_str(&format!(" AND labels->>'{}' = '{}'", label, v));
                    }
                    FilterValue::Multiple(values) => {
                        let values_str = values.iter().map(|v| format!("'{}'", v)).collect::<Vec<_>>().join(",");
                        sql.push_str(&format!(" AND labels->>'{}' IN ({})", label, values_str));
                    }
                }
            }
        }

        // GROUP BY 子句
        let mut group_parts = vec![];
        if req.step.is_some() {
            group_parts.push("1".to_string());  // time_bucket
        }
        if let Some(group_by) = &req.group_by {
            for (i, _) in group_by.iter().enumerate() {
                group_parts.push((i + 2).to_string());
            }
        }
        if !group_parts.is_empty() {
            sql.push_str(&format!(" GROUP BY {}", group_parts.join(", ")));
        }

        // ORDER BY 子句
        if req.step.is_some() {
            sql.push_str(" ORDER BY time_bucket ASC");
        } else if let Some(order) = &req.order_by {
            match order.as_str() {
                "value_desc" => sql.push_str(" ORDER BY value DESC"),
                "value_asc" => sql.push_str(" ORDER BY value ASC"),
                _ => {}
            }
        }

        // LIMIT
        if let Some(limit) = req.limit {
            sql.push_str(&format!(" LIMIT {}", limit));
        }

        Ok(sql)
    }
}
```

### 5.4 API 路由

```rust
// crates/orthic-console/src/api/metrics.rs

use axum::{routing::{get, post}, Json, Router};
use futures::future::join_all;

pub fn metrics_routes() -> Router<AppState> {
    Router::new()
        .route("/metrics/query", post(query_metrics))
        .route("/metrics/batch", post(batch_query_metrics))
        .route("/metrics/catalog", get(get_metrics_catalog))
}

// 单查询
async fn query_metrics(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthContext>,
    Json(req): Json<MetricsQueryRequest>,
) -> Result<Json<MetricsQueryResponse>, ApiError> {
    let response = state.metrics_service
        .query(auth.workspace_id, req)
        .await?;
    Ok(Json(response))
}

// 批量查询
async fn batch_query_metrics(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthContext>,
    Json(req): Json<BatchMetricsQueryRequest>,
) -> Result<Json<BatchMetricsQueryResponse>, ApiError> {
    let start = Instant::now();
    let workspace_id = auth.workspace_id.clone();

    // 并行执行所有查询
    let futures = req.queries.iter().map(|q| {
        let service = state.metrics_service.clone();
        let ws_id = workspace_id.clone();
        let mut query = q.query.clone();

        // 应用默认时间范围
        if query.time_range.start.is_empty() {
            if let Some(ref default_tr) = req.default_time_range {
                query.time_range = default_tr.clone();
            }
        }

        let query_id = q.id.clone();
        async move {
            match service.query(ws_id, query).await {
                Ok(response) => BatchQueryResult {
                    id: query_id,
                    response: Some(response),
                    error: None,
                },
                Err(e) => BatchQueryResult {
                    id: query_id,
                    response: None,
                    error: Some(e.to_string()),
                },
            }
        }
    });

    let results: Vec<BatchQueryResult> = join_all(futures).await;

    let successful = results.iter().filter(|r| r.response.is_some()).count();
    let failed = results.len() - successful;

    Ok(Json(BatchMetricsQueryResponse {
        results,
        meta: BatchMetricsMeta {
            total_queries: req.queries.len(),
            successful,
            failed,
            total_duration_ms: start.elapsed().as_millis() as u64,
        },
    }))
}

async fn get_metrics_catalog(
    State(state): State<AppState>,
) -> Result<Json<MetricsCatalog>, ApiError> {
    Ok(Json(METRICS_CATALOG.clone()))
}
```

### 5.5 DTO 定义

```rust
// crates/orthic-console/src/dto/metrics.rs

use serde::{Deserialize, Serialize};

// === 单查询 ===
#[derive(Debug, Clone, Deserialize)]
pub struct MetricsQueryRequest {
    pub metric: String,
    pub aggregation: String,
    #[serde(default)]
    pub distinct_by: Option<String>,
    #[serde(default)]
    pub group_by: Option<Vec<String>>,
    #[serde(default)]
    pub filters: Option<HashMap<String, FilterValue>>,
    pub time_range: TimeRange,
    #[serde(default)]
    pub step: Option<String>,
    #[serde(default)]
    pub limit: Option<usize>,
    #[serde(default)]
    pub order_by: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(untagged)]
pub enum FilterValue {
    Single(String),
    Multiple(Vec<String>),
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TimeRange {
    pub start: String,
    pub end: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct MetricsQueryResponse {
    pub meta: QueryMeta,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Vec<MetricResult>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub series: Option<Vec<MetricSeries>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct QueryMeta {
    pub metric: String,
    pub aggregation: String,
    pub group_by: Vec<String>,
    pub time_range: TimeRange,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<String>,
    pub executed_at: String,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct MetricResult {
    pub labels: HashMap<String, String>,
    pub value: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct MetricSeries {
    pub labels: HashMap<String, String>,
    pub values: Vec<(i64, f64)>,  // (timestamp_ms, value)
}

// === 批量查询 ===
#[derive(Debug, Clone, Deserialize)]
pub struct BatchMetricsQueryRequest {
    pub queries: Vec<BatchQueryItem>,
    #[serde(default)]
    pub default_time_range: Option<TimeRange>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct BatchQueryItem {
    pub id: String,
    pub query: MetricsQueryRequest,
}

#[derive(Debug, Clone, Serialize)]
pub struct BatchMetricsQueryResponse {
    pub results: Vec<BatchQueryResult>,
    pub meta: BatchMetricsMeta,
}

#[derive(Debug, Clone, Serialize)]
pub struct BatchQueryResult {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub response: Option<MetricsQueryResponse>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BatchMetricsMeta {
    pub total_queries: usize,
    pub successful: usize,
    pub failed: usize,
    pub total_duration_ms: u64,
}
```

---

## 六、前端实现

### 6.1 安装依赖

```bash
npm install @tremor/react@^3.18.0
```

### 6.2 目录结构

```
src/
├── api/
│   └── metrics.ts              # Metrics API 客户端
├── hooks/
│   └── useMetrics.ts           # 统一数据 Hook
├── lib/
│   └── metrics-transform.ts    # 数据格式转换
├── config/
│   └── metrics-tabs.ts         # Tab 配置
├── components/
│   └── metrics/
│       ├── MetricCard.tsx      # 指标卡片
│       ├── TimeSeriesChart.tsx # 时序图表
│       ├── BreakdownChart.tsx  # 分布图表
│       ├── MetricTable.tsx     # 指标表格
│       └── TabRenderer.tsx     # Tab 渲染器
└── pages/
    ├── Metrics.tsx             # 主页面
    └── metrics/
        └── ExplorerTab.tsx     # Explorer
```

### 6.3 API 客户端

```typescript
// src/api/metrics.ts
import { consoleApi } from './client';

export interface MetricsQuery {
  metric: string;
  aggregation: string;
  distinct_by?: string;
  group_by?: string[];
  filters?: Record<string, string | string[]>;
  time_range: { start: string; end: string };
  step?: string;
  limit?: number;
  order_by?: string;
}

export interface MetricResult {
  labels: Record<string, string>;
  value: number;
}

export interface MetricSeries {
  labels: Record<string, string>;
  values: [number, number][];
}

export interface MetricsResponse {
  meta: {
    metric: string;
    aggregation: string;
    group_by: string[];
    time_range: { start: string; end: string };
    step?: string;
    executed_at: string;
    duration_ms: number;
  };
  result?: MetricResult[];
  series?: MetricSeries[];
}

// 批量查询接口
export interface BatchQueryItem {
  id: string;
  query: MetricsQuery;
}

export interface BatchMetricsQueryRequest {
  queries: BatchQueryItem[];
  default_time_range?: { start: string; end: string };
}

export interface BatchMetricsQueryResponse {
  results: {
    id: string;
    response?: MetricsResponse;
    error?: string;
  }[];
  meta: {
    total_queries: number;
    successful: number;
    failed: number;
    total_duration_ms: number;
  };
}

export const metricsApi = {
  // 单查询
  query: async (req: MetricsQuery): Promise<MetricsResponse> => {
    const response = await consoleApi.post<MetricsResponse>('/metrics/query', req);
    return response.data;
  },

  // 批量查询 - 用于 Dashboard Tab 加载
  batchQuery: async (req: BatchMetricsQueryRequest): Promise<BatchMetricsQueryResponse> => {
    const response = await consoleApi.post<BatchMetricsQueryResponse>('/metrics/batch', req);
    return response.data;
  },

  // 获取指标目录
  getCatalog: async () => {
    const response = await consoleApi.get('/metrics/catalog');
    return response.data;
  },
};
```

### 6.4 核心 Hook

```typescript
// src/hooks/useMetrics.ts
import { useQuery } from '@tanstack/react-query';
import { metricsApi, MetricsQuery, MetricsResponse } from '@/api/metrics';

export function useMetrics(query: MetricsQuery, options?: { enabled?: boolean }) {
  return useQuery({
    queryKey: ['metrics', query],
    queryFn: () => metricsApi.query(query),
    staleTime: 60_000,
    ...options,
  });
}

// 便捷 Hook: 单值
export function useMetricValue(
  metric: string,
  aggregation: string,
  filters?: Record<string, string>,
  timeRange?: { start: string; end: string }
) {
  const { data } = useMetrics({
    metric,
    aggregation,
    filters,
    time_range: timeRange || getDefaultTimeRange(),
  });
  return data?.result?.[0]?.value ?? null;
}

// 便捷 Hook: 时序
export function useMetricSeries(
  metric: string,
  aggregation: string,
  groupBy?: string[],
  step?: string,
  timeRange?: { start: string; end: string }
) {
  const { data, isLoading } = useMetrics({
    metric,
    aggregation,
    group_by: groupBy,
    step: step || '1h',
    time_range: timeRange || getDefaultTimeRange(),
  });

  const chartData = useMemo(() => {
    if (!data?.series) return [];
    return transformToTremorFormat(data.series, groupBy);
  }, [data, groupBy]);

  return { data: chartData, isLoading };
}

// 便捷 Hook: 分组聚合
export function useMetricBreakdown(
  metric: string,
  aggregation: string,
  groupBy: string,
  timeRange?: { start: string; end: string }
) {
  const { data, isLoading } = useMetrics({
    metric,
    aggregation,
    group_by: [groupBy],
    time_range: timeRange || getDefaultTimeRange(),
  });

  const breakdownData = useMemo(() => {
    if (!data?.result) return [];
    return data.result.map(r => ({
      name: r.labels[groupBy] || 'unknown',
      value: r.value,
    }));
  }, [data, groupBy]);

  return { data: breakdownData, isLoading };
}

// ================================================================
// 批量查询 Hook - 用于高效加载整个 Tab
// ================================================================
export function useBatchMetrics(
  queries: BatchQueryItem[],
  timeRange: { start: string; end: string },
  options?: { enabled?: boolean }
) {
  return useQuery({
    queryKey: ['metrics-batch', queries, timeRange],
    queryFn: () => metricsApi.batchQuery({
      queries,
      default_time_range: timeRange,
    }),
    staleTime: 60_000,
    ...options,
  });
}

// Tab 加载 Hook - 根据 Tab 配置自动生成批量查询
export function useTabMetrics(
  config: TabConfig,
  timeRange: { start: string; end: string }
) {
  // 从 Tab 配置生成查询列表
  const queries = useMemo(() => {
    const result: BatchQueryItem[] = [];

    config.components.forEach((comp, idx) => {
      const baseId = `${config.id}_${comp.type}_${idx}`;

      // 主查询
      result.push({
        id: baseId,
        query: {
          metric: comp.metric,
          aggregation: comp.aggregation,
          filters: comp.filters,
          group_by: Array.isArray(comp.groupBy) ? comp.groupBy : comp.groupBy ? [comp.groupBy] : undefined,
          distinct_by: comp.distinctBy,
          step: comp.type === 'timeseries' ? '1h' : undefined,
          limit: comp.limit,
          time_range: timeRange,
        },
      });

      // 派生指标的额外查询
      if (comp.derived?.type === 'ratio') {
        result.push({
          id: `${baseId}_numerator`,
          query: {
            metric: comp.derived.numerator.metric,
            aggregation: comp.aggregation,
            filters: comp.derived.numerator.filters,
            time_range: timeRange,
          },
        });
        result.push({
          id: `${baseId}_denominator`,
          query: {
            metric: comp.derived.denominator.metric,
            aggregation: comp.aggregation,
            filters: comp.derived.denominator.filters,
            time_range: timeRange,
          },
        });
      }
    });

    return result;
  }, [config, timeRange]);

  const { data, isLoading, error } = useBatchMetrics(queries, timeRange);

  // 将批量结果转换为按组件 ID 索引的 Map
  const resultsMap = useMemo(() => {
    const map = new Map<string, MetricsResponse>();
    if (data?.results) {
      data.results.forEach(r => {
        if (r.response) {
          map.set(r.id, r.response);
        }
      });
    }
    return map;
  }, [data]);

  return { resultsMap, isLoading, error, meta: data?.meta };
}
```

### 6.5 数据转换

```typescript
// src/lib/metrics-transform.ts

// 转换为 Tremor 图表格式
export function transformToTremorFormat(
  series: MetricSeries[],
  groupBy?: string[]
): Record<string, string | number>[] {
  if (!series.length) return [];

  const timeMap = new Map<number, Record<string, string | number>>();
  const dimension = groupBy?.[0] || 'value';

  series.forEach(s => {
    const label = s.labels[dimension] || 'total';
    s.values.forEach(([ts, val]) => {
      const existing = timeMap.get(ts) || {
        time: formatTime(ts),
        timestamp: ts,
      };
      existing[label] = val;
      timeMap.set(ts, existing);
    });
  });

  return Array.from(timeMap.values())
    .sort((a, b) => (a.timestamp as number) - (b.timestamp as number));
}

// 格式化函数
export const formatters = {
  number: (v: number) => v.toLocaleString(),
  percent: (v: number) => `${v.toFixed(1)}%`,
  cost: (v: number) => `$${(v / 100_000_000).toFixed(4)}`,
  latency: (v: number) => v >= 1000 ? `${(v/1000).toFixed(2)}s` : `${Math.round(v)}ms`,
  qps: (v: number) => `${v.toFixed(2)}/s`,
  tokens: (v: number) => v >= 1_000_000 ? `${(v/1_000_000).toFixed(1)}M` : `${(v/1_000).toFixed(1)}K`,
};

function formatTime(ts: number): string {
  return new Date(ts).toLocaleTimeString('en-US', {
    hour: '2-digit',
    minute: '2-digit',
    hour12: false,
  });
}
```

### 6.6 通用组件

#### MetricCard

```typescript
// src/components/metrics/MetricCard.tsx
import { Card, SparkChart, Badge } from '@tremor/react';

interface MetricCardProps {
  title: string;
  metric: string;
  aggregation?: string;
  filters?: Record<string, string>;
  format?: keyof typeof formatters;
  showTrend?: boolean;
  showSparkline?: boolean;
  color?: string;
  timeRange: { start: string; end: string };
}

export function MetricCard({
  title,
  metric,
  aggregation = 'sum',
  filters,
  format = 'number',
  showTrend = false,
  showSparkline = false,
  color = 'blue',
  timeRange,
}: MetricCardProps) {
  const value = useMetricValue(metric, aggregation, filters, timeRange);
  const { data: sparkData } = useMetricSeries(metric, aggregation, undefined, '1h', timeRange);

  const formatter = formatters[format];
  const displayValue = value !== null ? formatter(value) : '—';

  return (
    <Card className="p-4">
      <p className="text-sm font-medium text-tremor-content">{title}</p>
      <p className="mt-2 text-2xl font-semibold text-tremor-content-strong">
        {displayValue}
      </p>
      {showSparkline && sparkData.length > 0 && (
        <SparkChart
          data={sparkData}
          categories={['total']}
          index="time"
          colors={[color]}
          className="mt-4 h-10"
        />
      )}
    </Card>
  );
}
```

#### TimeSeriesChart

```typescript
// src/components/metrics/TimeSeriesChart.tsx
import { Card, AreaChart, LineChart, BarChart, Title } from '@tremor/react';

interface TimeSeriesChartProps {
  title: string;
  metric: string;
  aggregation?: string;
  groupBy?: string[];
  chartType?: 'area' | 'line' | 'bar';
  stacked?: boolean;
  format?: keyof typeof formatters;
  colors?: string[];
  timeRange: { start: string; end: string };
}

export function TimeSeriesChart({
  title,
  metric,
  aggregation = 'sum',
  groupBy,
  chartType = 'area',
  stacked = false,
  format = 'number',
  colors,
  timeRange,
}: TimeSeriesChartProps) {
  const { data, isLoading } = useMetricSeries(metric, aggregation, groupBy, '1h', timeRange);

  const categories = useMemo(() => {
    if (!data.length) return [];
    return Object.keys(data[0]).filter(k => !['time', 'timestamp'].includes(k));
  }, [data]);

  const ChartComponent = { area: AreaChart, line: LineChart, bar: BarChart }[chartType];

  return (
    <Card>
      <Title>{title}</Title>
      <ChartComponent
        className="mt-4 h-72"
        data={data}
        index="time"
        categories={categories}
        colors={colors}
        valueFormatter={formatters[format]}
        showLegend={categories.length > 1}
        stack={stacked}
      />
    </Card>
  );
}
```

#### BreakdownChart

```typescript
// src/components/metrics/BreakdownChart.tsx
import { Card, DonutChart, BarChart, BarList, Title } from '@tremor/react';

interface BreakdownChartProps {
  title: string;
  metric: string;
  aggregation?: string;
  groupBy: string;
  chartType?: 'donut' | 'pie' | 'bar' | 'horizontal-bar' | 'list';
  format?: keyof typeof formatters;
  limit?: number;
  timeRange: { start: string; end: string };
}

export function BreakdownChart({
  title,
  metric,
  aggregation = 'sum',
  groupBy,
  chartType = 'donut',
  format = 'number',
  limit = 10,
  timeRange,
}: BreakdownChartProps) {
  const { data } = useMetricBreakdown(metric, aggregation, groupBy, timeRange);

  const limitedData = useMemo(() => {
    const sorted = [...data].sort((a, b) => b.value - a.value);
    if (sorted.length <= limit) return sorted;
    const top = sorted.slice(0, limit - 1);
    const otherSum = sorted.slice(limit - 1).reduce((sum, d) => sum + d.value, 0);
    return [...top, { name: 'Other', value: otherSum }];
  }, [data, limit]);

  if (chartType === 'list') {
    return (
      <Card>
        <Title>{title}</Title>
        <BarList data={limitedData} valueFormatter={formatters[format]} className="mt-4" />
      </Card>
    );
  }

  if (chartType === 'donut' || chartType === 'pie') {
    return (
      <Card>
        <Title>{title}</Title>
        <DonutChart
          data={limitedData}
          index="name"
          category="value"
          variant={chartType}
          valueFormatter={formatters[format]}
          className="mt-4 h-52"
        />
      </Card>
    );
  }

  return (
    <Card>
      <Title>{title}</Title>
      <BarChart
        data={limitedData}
        index="name"
        categories={['value']}
        layout={chartType === 'horizontal-bar' ? 'vertical' : 'horizontal'}
        valueFormatter={formatters[format]}
        className="mt-4 h-60"
      />
    </Card>
  );
}
```

### 6.7 Tab 配置 (完整版)

```typescript
// src/config/metrics-tabs.ts

export interface ComponentConfig {
  type: 'card' | 'timeseries' | 'breakdown' | 'table';
  title: string;
  metric: string;
  aggregation: string;
  filters?: Record<string, string | string[]>;
  groupBy?: string | string[];
  distinctBy?: string;
  chartType?: 'area' | 'line' | 'bar' | 'donut' | 'pie' | 'horizontal-bar' | 'list';
  stacked?: boolean;
  format?: 'number' | 'percent' | 'cost' | 'latency' | 'tokens' | 'qps';
  color?: string;
  showSparkline?: boolean;
  showTrend?: boolean;
  limit?: number;
  colSpan?: number;
  // 计算字段 (前端计算)
  derived?: {
    type: 'ratio';
    numerator: { metric: string; filters?: Record<string, string> };
    denominator: { metric: string; filters?: Record<string, string> };
  };
}

export interface TabConfig {
  id: string;
  title: string;
  description?: string;
  components: ComponentConfig[];
}

// =============================================================================
// Overview Tab - 全局概览
// =============================================================================
export const overviewTabConfig: TabConfig = {
  id: 'overview',
  title: 'Overview',
  description: '系统总体指标概览',
  components: [
    // Row 1: 核心卡片 (4 列)
    {
      type: 'card',
      title: 'Total Requests',
      metric: 'orthic_gateway_requests_total',
      aggregation: 'sum',
      format: 'number',
      showSparkline: true
    },
    {
      type: 'card',
      title: 'Success Rate',
      metric: 'orthic_gateway_requests_total',
      aggregation: 'sum',
      format: 'percent',
      derived: {
        type: 'ratio',
        numerator: { metric: 'orthic_gateway_requests_total', filters: { status: 'success' } },
        denominator: { metric: 'orthic_gateway_requests_total' }
      }
    },
    {
      type: 'card',
      title: 'Total Tokens',
      metric: 'orthic_gateway_tokens_total',
      aggregation: 'sum',
      format: 'tokens'
    },
    {
      type: 'card',
      title: 'Total Cost',
      metric: 'orthic_gateway_cost_micro_cents_total',
      aggregation: 'sum',
      format: 'cost',
      showTrend: true
    },
    // Row 2: 时序图 (2 + 2 列)
    {
      type: 'timeseries',
      title: 'Request Trend',
      metric: 'orthic_gateway_requests_total',
      aggregation: 'sum',
      chartType: 'area',
      colSpan: 2
    },
    {
      type: 'timeseries',
      title: 'Token Usage',
      metric: 'orthic_gateway_tokens_total',
      aggregation: 'sum',
      groupBy: ['direction'],
      chartType: 'area',
      stacked: true,
      colSpan: 2
    },
    // Row 3: 延迟 + 成本趋势
    {
      type: 'timeseries',
      title: 'P90 Latency',
      metric: 'orthic_gateway_request_duration_seconds',
      aggregation: 'p90',
      chartType: 'line',
      format: 'latency',
      colSpan: 2
    },
    {
      type: 'timeseries',
      title: 'Cost Trend',
      metric: 'orthic_gateway_cost_micro_cents_total',
      aggregation: 'sum',
      chartType: 'area',
      format: 'cost',
      colSpan: 2
    },
  ],
};

// =============================================================================
// Routes Tab - 路由分析
// =============================================================================
export const routesTabConfig: TabConfig = {
  id: 'routes',
  title: 'Routes',
  description: '按路由维度分析',
  components: [
    { type: 'card', title: 'Active Routes', metric: 'orthic_gateway_route_matches_total', aggregation: 'count_distinct', distinctBy: 'route_id', format: 'number' },
    { type: 'card', title: 'Total Requests', metric: 'orthic_gateway_requests_total', aggregation: 'sum', format: 'number' },
    { type: 'card', title: 'Cache Hit Rate', metric: 'orthic_gateway_cache_operations_total', aggregation: 'sum', format: 'percent',
      derived: {
        type: 'ratio',
        numerator: { metric: 'orthic_gateway_cache_operations_total', filters: { operation: 'hit' } },
        denominator: { metric: 'orthic_gateway_cache_operations_total', filters: { operation: ['hit', 'miss'] } }
      }
    },
    { type: 'card', title: 'Fallback Count', metric: 'orthic_gateway_fallbacks_total', aggregation: 'sum', format: 'number' },
    { type: 'timeseries', title: 'Requests by Route', metric: 'orthic_gateway_requests_total', aggregation: 'sum', groupBy: ['route_id'], chartType: 'area', stacked: true, colSpan: 2 },
    { type: 'timeseries', title: 'Latency by Route', metric: 'orthic_gateway_request_duration_seconds', aggregation: 'p90', groupBy: ['route_id'], chartType: 'line', format: 'latency', colSpan: 2 },
    { type: 'breakdown', title: 'Requests by Route', metric: 'orthic_gateway_requests_total', aggregation: 'sum', groupBy: 'route_id', chartType: 'horizontal-bar', limit: 10, colSpan: 2 },
    { type: 'breakdown', title: 'Cost by Route', metric: 'orthic_gateway_cost_micro_cents_total', aggregation: 'sum', groupBy: 'route_id', chartType: 'horizontal-bar', format: 'cost', limit: 10, colSpan: 2 },
  ],
};

// =============================================================================
// API Keys Tab - API Key 分析
// =============================================================================
export const apiKeysTabConfig: TabConfig = {
  id: 'api-keys',
  title: 'API Keys',
  description: '按 API Key 维度分析',
  components: [
    { type: 'card', title: 'Active Keys', metric: 'orthic_gateway_api_key_requests_total', aggregation: 'count_distinct', distinctBy: 'api_key_id', format: 'number' },
    { type: 'card', title: 'Total Requests', metric: 'orthic_gateway_api_key_requests_total', aggregation: 'sum', format: 'number' },
    { type: 'card', title: 'Total Tokens', metric: 'orthic_gateway_api_key_tokens_total', aggregation: 'sum', format: 'tokens' },
    { type: 'card', title: 'Total Cost', metric: 'orthic_gateway_api_key_cost_micro_cents_total', aggregation: 'sum', format: 'cost' },
    { type: 'timeseries', title: 'Requests by API Key', metric: 'orthic_gateway_api_key_requests_total', aggregation: 'sum', groupBy: ['api_key_id'], chartType: 'area', stacked: true, colSpan: 2 },
    { type: 'timeseries', title: 'Tokens by API Key', metric: 'orthic_gateway_api_key_tokens_total', aggregation: 'sum', groupBy: ['api_key_id'], chartType: 'area', stacked: true, colSpan: 2 },
    { type: 'breakdown', title: 'Top API Keys by Requests', metric: 'orthic_gateway_api_key_requests_total', aggregation: 'sum', groupBy: 'api_key_id', chartType: 'list', limit: 10, colSpan: 2 },
    { type: 'breakdown', title: 'Top API Keys by Cost', metric: 'orthic_gateway_api_key_cost_micro_cents_total', aggregation: 'sum', groupBy: 'api_key_id', chartType: 'list', format: 'cost', limit: 10, colSpan: 2 },
  ],
};

// =============================================================================
// Providers Tab - Provider 分析
// =============================================================================
export const providersTabConfig: TabConfig = {
  id: 'providers',
  title: 'Providers',
  description: '按 Provider 维度分析',
  components: [
    { type: 'card', title: 'Active Providers', metric: 'orthic_gateway_requests_total', aggregation: 'count_distinct', distinctBy: 'provider', format: 'number' },
    { type: 'card', title: 'Models Used', metric: 'orthic_gateway_requests_total', aggregation: 'count_distinct', distinctBy: 'model', format: 'number' },
    { type: 'card', title: 'Total Requests', metric: 'orthic_gateway_requests_total', aggregation: 'sum', format: 'number' },
    { type: 'card', title: 'Total Cost', metric: 'orthic_gateway_cost_micro_cents_total', aggregation: 'sum', format: 'cost' },
    { type: 'timeseries', title: 'QPS by Provider', metric: 'orthic_gateway_requests_total', aggregation: 'rate', groupBy: ['provider'], chartType: 'line', format: 'qps', colSpan: 2 },
    { type: 'timeseries', title: 'Error Rate by Provider', metric: 'orthic_gateway_requests_total', aggregation: 'sum', groupBy: ['provider', 'status'], chartType: 'line', colSpan: 2 },
    { type: 'timeseries', title: 'P50 Latency', metric: 'orthic_gateway_request_duration_seconds', aggregation: 'p50', groupBy: ['provider'], chartType: 'line', format: 'latency', colSpan: 1 },
    { type: 'timeseries', title: 'P90 Latency', metric: 'orthic_gateway_request_duration_seconds', aggregation: 'p90', groupBy: ['provider'], chartType: 'line', format: 'latency', colSpan: 1 },
    { type: 'timeseries', title: 'P95 Latency', metric: 'orthic_gateway_request_duration_seconds', aggregation: 'p95', groupBy: ['provider'], chartType: 'line', format: 'latency', colSpan: 1 },
    { type: 'timeseries', title: 'P99 Latency', metric: 'orthic_gateway_request_duration_seconds', aggregation: 'p99', groupBy: ['provider'], chartType: 'line', format: 'latency', colSpan: 1 },
    { type: 'breakdown', title: 'Requests by Provider', metric: 'orthic_gateway_requests_total', aggregation: 'sum', groupBy: 'provider', chartType: 'donut', colSpan: 2 },
    { type: 'breakdown', title: 'Cost by Provider', metric: 'orthic_gateway_cost_micro_cents_total', aggregation: 'sum', groupBy: 'provider', chartType: 'horizontal-bar', format: 'cost', colSpan: 2 },
    { type: 'breakdown', title: 'Requests by Model', metric: 'orthic_gateway_requests_total', aggregation: 'sum', groupBy: 'model', chartType: 'horizontal-bar', limit: 15, colSpan: 2 },
    { type: 'breakdown', title: 'Cost by Model', metric: 'orthic_gateway_cost_micro_cents_total', aggregation: 'sum', groupBy: 'model', chartType: 'horizontal-bar', format: 'cost', limit: 15, colSpan: 2 },
  ],
};

// =============================================================================
// Errors Tab - 错误分析
// =============================================================================
export const errorsTabConfig: TabConfig = {
  id: 'errors',
  title: 'Errors',
  description: '错误监控与分析',
  components: [
    { type: 'card', title: 'Total Errors', metric: 'orthic_gateway_requests_total', aggregation: 'sum', filters: { status: 'error' }, format: 'number', color: 'red' },
    { type: 'card', title: 'Error Rate', metric: 'orthic_gateway_requests_total', aggregation: 'sum', format: 'percent', color: 'red',
      derived: {
        type: 'ratio',
        numerator: { metric: 'orthic_gateway_requests_total', filters: { status: 'error' } },
        denominator: { metric: 'orthic_gateway_requests_total' }
      }
    },
    { type: 'card', title: 'Rate Limit Errors', metric: 'orthic_gateway_requests_total', aggregation: 'sum', filters: { status: 'error', error_type: 'rate_limit' }, format: 'number', color: 'amber' },
    { type: 'card', title: 'Upstream Errors', metric: 'orthic_gateway_requests_total', aggregation: 'sum', filters: { status: 'error', error_type: 'upstream_error' }, format: 'number', color: 'red' },
    { type: 'timeseries', title: 'Errors by Type', metric: 'orthic_gateway_requests_total', aggregation: 'sum', filters: { status: 'error' }, groupBy: ['error_type'], chartType: 'area', stacked: true, colSpan: 2 },
    { type: 'timeseries', title: 'Errors by Provider', metric: 'orthic_gateway_requests_total', aggregation: 'sum', filters: { status: 'error' }, groupBy: ['provider'], chartType: 'line', colSpan: 2 },
    { type: 'breakdown', title: 'Error Distribution', metric: 'orthic_gateway_requests_total', aggregation: 'sum', filters: { status: 'error' }, groupBy: 'error_type', chartType: 'donut', colSpan: 2 },
    { type: 'breakdown', title: 'Top Error Routes', metric: 'orthic_gateway_requests_total', aggregation: 'sum', filters: { status: 'error' }, groupBy: 'route_id', chartType: 'list', limit: 10, colSpan: 2 },
  ],
};

// =============================================================================
// Costs Tab - 成本分析
// =============================================================================
export const costsTabConfig: TabConfig = {
  id: 'costs',
  title: 'Costs',
  description: '成本监控与分析',
  components: [
    { type: 'card', title: 'Total Cost', metric: 'orthic_gateway_cost_micro_cents_total', aggregation: 'sum', format: 'cost' },
    { type: 'card', title: 'Avg Cost/Request', metric: 'orthic_gateway_cost_micro_cents_total', aggregation: 'avg', format: 'cost' },
    { type: 'card', title: 'Cost Saved (Cache)', metric: 'orthic_gateway_cache_cost_saved_micro_cents_total', aggregation: 'sum', format: 'cost', color: 'green' },
    { type: 'card', title: 'Budget Usage', metric: 'orthic_gateway_budget_used_micro_cents', aggregation: 'max', filters: { budget_type: 'monthly' }, format: 'cost' },
    { type: 'timeseries', title: 'Cost Trend', metric: 'orthic_gateway_cost_micro_cents_total', aggregation: 'sum', chartType: 'area', format: 'cost', colSpan: 2 },
    { type: 'timeseries', title: 'Cost by Provider', metric: 'orthic_gateway_cost_micro_cents_total', aggregation: 'sum', groupBy: ['provider'], chartType: 'area', stacked: true, format: 'cost', colSpan: 2 },
    { type: 'breakdown', title: 'Cost by Provider', metric: 'orthic_gateway_cost_micro_cents_total', aggregation: 'sum', groupBy: 'provider', chartType: 'donut', format: 'cost', colSpan: 2 },
    { type: 'breakdown', title: 'Cost by Model', metric: 'orthic_gateway_cost_micro_cents_total', aggregation: 'sum', groupBy: 'model', chartType: 'horizontal-bar', format: 'cost', limit: 10, colSpan: 2 },
    { type: 'breakdown', title: 'Cost by Route', metric: 'orthic_gateway_cost_micro_cents_total', aggregation: 'sum', groupBy: 'route_id', chartType: 'horizontal-bar', format: 'cost', limit: 10, colSpan: 2 },
    { type: 'breakdown', title: 'Cost by API Key', metric: 'orthic_gateway_api_key_cost_micro_cents_total', aggregation: 'sum', groupBy: 'api_key_id', chartType: 'horizontal-bar', format: 'cost', limit: 10, colSpan: 2 },
  ],
};

// =============================================================================
// Cache Tab - 缓存分析
// =============================================================================
export const cacheTabConfig: TabConfig = {
  id: 'cache',
  title: 'Cache',
  description: '缓存效果分析',
  components: [
    { type: 'card', title: 'Cache Hit Rate', metric: 'orthic_gateway_cache_operations_total', aggregation: 'sum', format: 'percent',
      derived: {
        type: 'ratio',
        numerator: { metric: 'orthic_gateway_cache_operations_total', filters: { operation: 'hit' } },
        denominator: { metric: 'orthic_gateway_cache_operations_total', filters: { operation: ['hit', 'miss'] } }
      }
    },
    { type: 'card', title: 'Tokens Saved', metric: 'orthic_gateway_cache_tokens_saved_total', aggregation: 'sum', format: 'tokens', color: 'green' },
    { type: 'card', title: 'Cost Saved', metric: 'orthic_gateway_cache_cost_saved_micro_cents_total', aggregation: 'sum', format: 'cost', color: 'green' },
    { type: 'card', title: 'Cache Operations', metric: 'orthic_gateway_cache_operations_total', aggregation: 'sum', format: 'number' },
    { type: 'timeseries', title: 'Cache Operations', metric: 'orthic_gateway_cache_operations_total', aggregation: 'sum', groupBy: ['operation'], chartType: 'area', stacked: true, colSpan: 2 },
    { type: 'timeseries', title: 'Cache by Type', metric: 'orthic_gateway_cache_operations_total', aggregation: 'sum', groupBy: ['cache_type'], chartType: 'line', colSpan: 2 },
    { type: 'breakdown', title: 'Operations by Type', metric: 'orthic_gateway_cache_operations_total', aggregation: 'sum', groupBy: 'operation', chartType: 'donut', colSpan: 2 },
    { type: 'breakdown', title: 'Hit Rate by Route', metric: 'orthic_gateway_cache_operations_total', aggregation: 'sum', filters: { operation: 'hit' }, groupBy: 'route_id', chartType: 'list', limit: 10, colSpan: 2 },
  ],
};

// =============================================================================
// Guardrails Tab - 安全防护分析
// =============================================================================
export const guardrailsTabConfig: TabConfig = {
  id: 'guardrails',
  title: 'Guardrails',
  description: '内容安全与防护分析',
  components: [
    { type: 'card', title: 'Total Checks', metric: 'orthic_gateway_guardrails_total', aggregation: 'sum', format: 'number' },
    { type: 'card', title: 'Triggered', metric: 'orthic_gateway_guardrails_total', aggregation: 'sum', filters: { result: 'triggered' }, format: 'number', color: 'red' },
    { type: 'card', title: 'Blocked', metric: 'orthic_gateway_guardrails_total', aggregation: 'sum', filters: { action: 'block' }, format: 'number', color: 'red' },
    { type: 'card', title: 'Masked', metric: 'orthic_gateway_guardrails_total', aggregation: 'sum', filters: { action: 'mask' }, format: 'number', color: 'amber' },
    { type: 'timeseries', title: 'Guardrail Events', metric: 'orthic_gateway_guardrails_total', aggregation: 'sum', groupBy: ['result'], chartType: 'area', stacked: true, colSpan: 2 },
    { type: 'timeseries', title: 'By Guard Type', metric: 'orthic_gateway_guardrails_total', aggregation: 'sum', filters: { result: 'triggered' }, groupBy: ['guard_type'], chartType: 'line', colSpan: 2 },
    { type: 'breakdown', title: 'By Guard Type', metric: 'orthic_gateway_guardrails_total', aggregation: 'sum', filters: { result: 'triggered' }, groupBy: 'guard_type', chartType: 'donut', colSpan: 2 },
    { type: 'breakdown', title: 'By Action', metric: 'orthic_gateway_guardrails_total', aggregation: 'sum', filters: { result: 'triggered' }, groupBy: 'action', chartType: 'donut', colSpan: 2 },
  ],
};

// =============================================================================
// All Tab Configs Export
// =============================================================================
export const allTabConfigs: TabConfig[] = [
  overviewTabConfig,
  routesTabConfig,
  apiKeysTabConfig,
  providersTabConfig,
  errorsTabConfig,
  costsTabConfig,
  cacheTabConfig,
  guardrailsTabConfig,
];
```

### 6.8 Tab 渲染器 (批量查询版)

```typescript
// src/components/metrics/TabRenderer.tsx
import { TabConfig, ComponentConfig } from '@/config/metrics-tabs';
import { useTabMetrics } from '@/hooks/useMetrics';
import { MetricCard } from './MetricCard';
import { TimeSeriesChart } from './TimeSeriesChart';
import { BreakdownChart } from './BreakdownChart';
import { Skeleton } from '@tremor/react';

interface TabRendererProps {
  config: TabConfig;
  timeRange: { start: string; end: string };
}

export function TabRenderer({ config, timeRange }: TabRendererProps) {
  // 使用批量查询一次性加载所有数据
  const { resultsMap, isLoading, error } = useTabMetrics(config, timeRange);

  if (error) {
    return <div className="text-red-500">Failed to load metrics: {error.message}</div>;
  }

  return (
    <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-4">
      {config.components.map((comp, idx) => {
        const baseId = `${config.id}_${comp.type}_${idx}`;
        const colSpan = comp.colSpan ? `lg:col-span-${comp.colSpan}` : '';

        // 从预加载的结果中获取数据
        const mainData = resultsMap.get(baseId);
        const numeratorData = comp.derived ? resultsMap.get(`${baseId}_numerator`) : undefined;
        const denominatorData = comp.derived ? resultsMap.get(`${baseId}_denominator`) : undefined;

        // 计算派生值
        let value: number | null = null;
        if (comp.derived?.type === 'ratio' && numeratorData && denominatorData) {
          const num = numeratorData.result?.[0]?.value ?? 0;
          const den = denominatorData.result?.[0]?.value ?? 0;
          value = den > 0 ? (num / den) * 100 : 0;
        } else if (mainData) {
          value = mainData.result?.[0]?.value ?? null;
        }

        if (isLoading) {
          return <div key={idx} className={colSpan}><Skeleton className="h-32" /></div>;
        }

        switch (comp.type) {
          case 'card':
            return (
              <div key={idx} className={colSpan}>
                <MetricCard
                  {...comp}
                  value={value}
                  sparkData={mainData?.series?.[0]?.values}
                />
              </div>
            );
          case 'timeseries':
            return (
              <div key={idx} className={colSpan}>
                <TimeSeriesChart
                  {...comp}
                  data={mainData?.series}
                />
              </div>
            );
          case 'breakdown':
            return (
              <div key={idx} className={colSpan}>
                <BreakdownChart
                  {...comp}
                  data={mainData?.result}
                />
              </div>
            );
          default:
            return null;
        }
      })}
    </div>
  );
}
```

### 6.9 优化后的组件 (接收预加载数据)

```typescript
// src/components/metrics/MetricCard.tsx (优化版)
import { Card, SparkChart } from '@tremor/react';
import { formatters } from '@/lib/metrics-transform';

interface MetricCardProps {
  title: string;
  value: number | null;
  format?: keyof typeof formatters;
  color?: string;
  showSparkline?: boolean;
  sparkData?: [number, number][];  // 预加载的 sparkline 数据
}

export function MetricCard({
  title,
  value,
  format = 'number',
  color = 'blue',
  showSparkline = false,
  sparkData,
}: MetricCardProps) {
  const formatter = formatters[format];
  const displayValue = value !== null ? formatter(value) : '—';

  const sparkChartData = useMemo(() => {
    if (!sparkData) return [];
    return sparkData.map(([ts, val]) => ({
      time: new Date(ts).toLocaleTimeString('en-US', { hour: '2-digit', minute: '2-digit' }),
      value: val,
    }));
  }, [sparkData]);

  return (
    <Card className="p-4">
      <p className="text-sm font-medium text-tremor-content">{title}</p>
      <p className="mt-2 text-2xl font-semibold text-tremor-content-strong">
        {displayValue}
      </p>
      {showSparkline && sparkChartData.length > 0 && (
        <SparkChart
          data={sparkChartData}
          categories={['value']}
          index="time"
          colors={[color]}
          className="mt-4 h-10"
        />
      )}
    </Card>
  );
}

// src/components/metrics/TimeSeriesChart.tsx (优化版)
import { Card, AreaChart, LineChart, BarChart, Title } from '@tremor/react';
import { transformToTremorFormat, formatters } from '@/lib/metrics-transform';

interface TimeSeriesChartProps {
  title: string;
  data?: MetricSeries[];
  groupBy?: string[];
  chartType?: 'area' | 'line' | 'bar';
  stacked?: boolean;
  format?: keyof typeof formatters;
  colors?: string[];
}

export function TimeSeriesChart({
  title,
  data,
  groupBy,
  chartType = 'area',
  stacked = false,
  format = 'number',
  colors,
}: TimeSeriesChartProps) {
  const chartData = useMemo(() => {
    if (!data) return [];
    return transformToTremorFormat(data, groupBy);
  }, [data, groupBy]);

  const categories = useMemo(() => {
    if (!chartData.length) return [];
    return Object.keys(chartData[0]).filter(k => !['time', 'timestamp'].includes(k));
  }, [chartData]);

  const ChartComponent = { area: AreaChart, line: LineChart, bar: BarChart }[chartType];

  return (
    <Card>
      <Title>{title}</Title>
      <ChartComponent
        className="mt-4 h-72"
        data={chartData}
        index="time"
        categories={categories}
        colors={colors}
        valueFormatter={formatters[format]}
        showLegend={categories.length > 1}
        stack={stacked}
      />
    </Card>
  );
}

// src/components/metrics/BreakdownChart.tsx (优化版)
import { Card, DonutChart, BarChart, BarList, Title } from '@tremor/react';
import { formatters } from '@/lib/metrics-transform';

interface BreakdownChartProps {
  title: string;
  data?: MetricResult[];
  groupBy: string;
  chartType?: 'donut' | 'pie' | 'bar' | 'horizontal-bar' | 'list';
  format?: keyof typeof formatters;
  limit?: number;
}

export function BreakdownChart({
  title,
  data,
  groupBy,
  chartType = 'donut',
  format = 'number',
  limit = 10,
}: BreakdownChartProps) {
  const chartData = useMemo(() => {
    if (!data) return [];
    const mapped = data.map(r => ({
      name: r.labels[groupBy] || 'unknown',
      value: r.value,
    }));
    const sorted = [...mapped].sort((a, b) => b.value - a.value);
    if (sorted.length <= limit) return sorted;
    const top = sorted.slice(0, limit - 1);
    const otherSum = sorted.slice(limit - 1).reduce((sum, d) => sum + d.value, 0);
    return [...top, { name: 'Other', value: otherSum }];
  }, [data, groupBy, limit]);

  if (chartType === 'list') {
    return (
      <Card>
        <Title>{title}</Title>
        <BarList data={chartData} valueFormatter={formatters[format]} className="mt-4" />
      </Card>
    );
  }

  if (chartType === 'donut' || chartType === 'pie') {
    return (
      <Card>
        <Title>{title}</Title>
        <DonutChart
          data={chartData}
          index="name"
          category="value"
          variant={chartType}
          valueFormatter={formatters[format]}
          className="mt-4 h-52"
        />
      </Card>
    );
  }

  return (
    <Card>
      <Title>{title}</Title>
      <BarChart
        data={chartData}
        index="name"
        categories={['value']}
        layout={chartType === 'horizontal-bar' ? 'vertical' : 'horizontal'}
        valueFormatter={formatters[format]}
        className="mt-4 h-60"
      />
    </Card>
  );
}
```

### 6.10 主页面

```typescript
// src/pages/Metrics.tsx
import { Tabs, TabsList, TabsTrigger, TabsContent } from '@tremor/react';
import { TabRenderer } from '@/components/metrics/TabRenderer';
import { ExplorerTab } from './metrics/ExplorerTab';
import * as tabConfigs from '@/config/metrics-tabs';

export function MetricsPage() {
  const [activeTab, setActiveTab] = useState('overview');
  const [timeRange, setTimeRange] = useState(getDefaultTimeRange());

  return (
    <div className="p-6 space-y-6">
      <div className="flex justify-between items-center">
        <h1 className="text-2xl font-bold">Metrics</h1>
        <TimeRangeSelector value={timeRange} onChange={setTimeRange} />
      </div>

      <Tabs value={activeTab} onValueChange={setActiveTab}>
        <TabsList>
          <TabsTrigger value="overview">Overview</TabsTrigger>
          <TabsTrigger value="routes">Routes</TabsTrigger>
          <TabsTrigger value="keys">API Keys</TabsTrigger>
          <TabsTrigger value="providers">Providers</TabsTrigger>
          <TabsTrigger value="errors">Errors</TabsTrigger>
          <TabsTrigger value="costs">Costs</TabsTrigger>
          <TabsTrigger value="explorer">Explorer</TabsTrigger>
        </TabsList>

        <TabsContent value="overview">
          <TabRenderer config={tabConfigs.overviewTabConfig} timeRange={timeRange} />
        </TabsContent>
        <TabsContent value="routes">
          <TabRenderer config={tabConfigs.routesTabConfig} timeRange={timeRange} />
        </TabsContent>
        <TabsContent value="keys">
          <TabRenderer config={tabConfigs.apiKeysTabConfig} timeRange={timeRange} />
        </TabsContent>
        <TabsContent value="providers">
          <TabRenderer config={tabConfigs.providersTabConfig} timeRange={timeRange} />
        </TabsContent>
        <TabsContent value="errors">
          <TabRenderer config={tabConfigs.errorsTabConfig} timeRange={timeRange} />
        </TabsContent>
        <TabsContent value="costs">
          <TabRenderer config={tabConfigs.costsTabConfig} timeRange={timeRange} />
        </TabsContent>
        <TabsContent value="explorer">
          <ExplorerTab timeRange={timeRange} />
        </TabsContent>
      </Tabs>
    </div>
  );
}
```

---

## 七、迁移计划

### Phase 1: 后端 API (Week 1-2)

1. 创建 `metrics_hourly` 表
2. 实现数据采集 (从 Pipeline Context 写入)
3. 实现 `POST /metrics/query` API
4. 添加单元测试

### Phase 2: 前端基础组件 (Week 2-3)

1. 安装 Tremor React
2. 实现 `useMetrics` Hook
3. 实现通用组件 (MetricCard, TimeSeriesChart, BreakdownChart)
4. 实现 TabRenderer

### Phase 3: Tab 迁移 (Week 3-4)

1. 创建 Tab 配置文件
2. 逐个 Tab 迁移到配置驱动
3. 移除旧代码

### Phase 4: Explorer 实现 (Week 4-5)

1. 实现 Explorer UI
2. 支持保存/分享视图
3. 性能优化

---

## 八、附录

### A. 完整 API 接口总结

#### 端点列表

| 方法 | 端点 | 描述 |
|------|------|------|
| `POST` | `/api/admin/metrics/query` | 单指标查询 |
| `POST` | `/api/admin/metrics/batch` | 批量查询 (推荐) |
| `GET` | `/api/admin/metrics/catalog` | 获取指标目录 |

#### 请求参数速查

```typescript
// 单查询
POST /api/admin/metrics/query
{
  metric: string;           // 必填: 指标名称 (orthic_gateway_*)
  aggregation: string;      // 必填: sum | avg | min | max | count | rate | p50 | p90 | p95 | p99 | count_distinct
  distinct_by?: string;     // count_distinct 时使用
  group_by?: string[];      // 分组维度
  filters?: Record<string, string | string[]>;  // 过滤条件
  time_range: { start: string; end: string };   // 必填: ISO 8601 时间
  step?: string;            // 时序: 1m | 5m | 15m | 1h | 6h | 1d | 1w
  limit?: number;           // 结果限制
  order_by?: string;        // 排序: value_asc | value_desc | label_asc | label_desc
}

// 批量查询
POST /api/admin/metrics/batch
{
  queries: { id: string; query: MetricsQueryRequest }[];
  default_time_range?: { start: string; end: string };
}
```

#### 响应格式速查

```typescript
// 聚合查询响应 (无 step)
{
  meta: { metric, aggregation, group_by, time_range, executed_at, duration_ms },
  result: [{ labels: Record<string, string>, value: number }]
}

// 时序查询响应 (有 step)
{
  meta: { metric, aggregation, group_by, time_range, step, executed_at, duration_ms },
  series: [{ labels: Record<string, string>, values: [[timestamp_ms, value]] }]
}
```

### B. 旧 API 到新 API 映射

| 旧 API | 新查询 |
|--------|--------|
| `GET /usage/overview` | `{ metric: "orthic_gateway_requests_total", aggregation: "sum" }` + 其他 |
| `GET /usage/timeseries` | `{ metric: "orthic_gateway_requests_total", aggregation: "sum", step: "1h" }` |
| `GET /usage/by-model` | `{ metric: "orthic_gateway_requests_total", aggregation: "sum", group_by: ["model"] }` |
| `GET /usage/by-route` | `{ metric: "orthic_gateway_requests_total", aggregation: "sum", group_by: ["route_id"] }` |
| `GET /usage/by-api-key` | `{ metric: "orthic_gateway_api_key_requests_total", aggregation: "sum", group_by: ["api_key_id"] }` |

### C. 指标名称速查表

| 类别 | 指标名称 | 类型 | 用途 |
|------|----------|------|------|
| **请求** | `orthic_gateway_requests_total` | Counter | 总请求数 |
| | `orthic_gateway_request_duration_seconds` | Histogram | 请求延迟 |
| | `orthic_gateway_tokens_total` | Counter | Token 数 |
| | `orthic_gateway_cost_micro_cents_total` | Counter | 成本 |
| | `orthic_gateway_ttft_seconds` | Histogram | 首 Token 时间 |
| **API Key** | `orthic_gateway_api_key_requests_total` | Counter | 按 Key 请求数 |
| | `orthic_gateway_api_key_tokens_total` | Counter | 按 Key Token |
| | `orthic_gateway_api_key_cost_micro_cents_total` | Counter | 按 Key 成本 |
| **缓存** | `orthic_gateway_cache_operations_total` | Counter | 缓存操作 |
| | `orthic_gateway_cache_tokens_saved_total` | Counter | 节省 Token |
| | `orthic_gateway_cache_cost_saved_micro_cents_total` | Counter | 节省成本 |
| **路由** | `orthic_gateway_route_matches_total` | Counter | 路由匹配 |
| | `orthic_gateway_fallbacks_total` | Counter | Fallback 事件 |
| | `orthic_gateway_retries_total` | Counter | 重试 |
| **Guardrails** | `orthic_gateway_guardrails_total` | Counter | 守护检查 |
| **配额** | `orthic_gateway_quota_remaining` | Gauge | 剩余配额 |
| | `orthic_gateway_budget_used_micro_cents` | Gauge | 预算使用 |
| **Provider** | `orthic_gateway_provider_requests_total` | Counter | Provider 请求 |
| | `orthic_gateway_provider_duration_seconds` | Histogram | Provider 延迟 |
| | `orthic_gateway_provider_healthy` | Gauge | Provider 健康 |

### D. 常用标签速查

| 标签 | 描述 | 示例值 |
|------|------|--------|
| `org_id` | 组织 ID | `org_abc123` |
| `workspace_id` | 工作空间 ID | `ws_xyz789` |
| `route_id` | 路由 ID | `rt_abc123` |
| `api_key_id` | API Key ID | `ak_xyz789` |
| `provider` | LLM 提供商 | `openai`, `anthropic`, `google` |
| `model` | 模型名称 | `gpt-4o`, `claude-3-5-sonnet` |
| `status` | 请求状态 | `success`, `error` |
| `error_type` | 错误类型 | `rate_limit`, `timeout`, `upstream_error` |
| `direction` | Token 方向 | `input`, `output` |
| `operation` | 操作类型 | `hit`, `miss`, `write` (cache) |
| `guard_type` | 守护类型 | `pii`, `injection`, `moderation` |
| `result` | 检查结果 | `triggered`, `passed` |

### E. 参考资料

- [Tremor React](https://tremor.so/)
- [Prometheus Query API](https://prometheus.io/docs/prometheus/latest/querying/api/)
- [TimescaleDB](https://docs.timescale.com/)
- [React Query](https://tanstack.com/query/latest)
