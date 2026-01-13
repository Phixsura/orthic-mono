# Metrics 统一数据模型设计

## 一、设计目标

1. **数据源收敛**: 所有指标来自统一的 Metric 数据源
2. **组件复用**: 不同 Tab 的组件只是换了展示方式，数据源一致
3. **Explorer 自由探索**: 用户可以任意组合指标、维度、可视化组件
4. **类 Prometheus 体验**: 参考成熟的可观测性方案

---

## 二、核心指标定义 (Metrics Catalog)

### 2.1 指标类型

| 类型 | 说明 | 示例 |
|------|------|------|
| `counter` | 单调递增计数器 | 请求数、Token 数、费用 |
| `gauge` | 可增可减的瞬时值 | 活跃连接数、队列长度 |
| `histogram` | 分布统计 | 延迟分位数 |

### 2.2 指标目录

```yaml
metrics:
  # ==================== Counters ====================
  - name: orthic_requests_total
    type: counter
    description: Total number of requests
    unit: requests
    labels: [provider, model, route_id, api_key_id, status, status_code]

  - name: orthic_tokens_total
    type: counter
    description: Total tokens processed
    unit: tokens
    labels: [provider, model, route_id, api_key_id, direction]  # direction: input/output

  - name: orthic_cost_total
    type: counter
    description: Total cost in micro-cents
    unit: micro_cents
    labels: [provider, model, route_id, api_key_id]

  - name: orthic_errors_total
    type: counter
    description: Total errors
    unit: errors
    labels: [provider, model, route_id, api_key_id, error_type, status_code]

  # ==================== Histograms ====================
  - name: orthic_request_duration_seconds
    type: histogram
    description: Request latency distribution
    unit: seconds
    labels: [provider, model, route_id, api_key_id]
    buckets: [0.05, 0.1, 0.25, 0.5, 1, 2.5, 5, 10]

  - name: orthic_ttft_seconds
    type: histogram
    description: Time to first token
    unit: seconds
    labels: [provider, model, route_id]
    buckets: [0.1, 0.25, 0.5, 1, 2, 5]

  # ==================== Gauges ====================
  - name: orthic_active_requests
    type: gauge
    description: Currently active requests
    unit: requests
    labels: [provider, model, route_id]

  - name: orthic_quota_usage
    type: gauge
    description: Current quota usage percentage
    unit: percent
    labels: [api_key_id, quota_type]  # quota_type: rpm/tpm/rpd/tpd
```

### 2.3 标签定义

| Label | 描述 | 示例值 |
|-------|------|--------|
| `provider` | LLM 提供商 | `openai`, `anthropic`, `google` |
| `model` | 模型名称 | `gpt-4o`, `claude-3-5-sonnet` |
| `route_id` | 路由 ID | `rt_abc123` |
| `api_key_id` | API Key ID | `ak_xyz789` |
| `status` | 请求状态 | `success`, `error` |
| `status_code` | HTTP 状态码 | `200`, `429`, `500` |
| `error_type` | 错误类型 | `rate_limit`, `timeout`, `auth_error` |
| `direction` | Token 方向 | `input`, `output` |

---

## 三、统一查询 API

### 3.1 查询请求格式

```typescript
interface MetricsQuery {
  // 指标名称
  metric: string;

  // 聚合函数
  aggregation: 'sum' | 'avg' | 'max' | 'min' | 'count' | 'rate' | 'p50' | 'p90' | 'p95' | 'p99';

  // 分组维度
  group_by?: string[];

  // 过滤条件
  filters?: Record<string, string | string[]>;

  // 时间范围
  time_range: {
    start: string;  // ISO 8601
    end: string;
  };

  // 时间粒度 (用于时序数据)
  step?: string;  // '1m', '5m', '1h', '1d'
}
```

### 3.2 查询响应格式

```typescript
interface MetricsResponse {
  // 元信息
  meta: {
    metric: string;
    aggregation: string;
    group_by: string[];
    time_range: { start: string; end: string };
    step?: string;
  };

  // 聚合结果 (非时序)
  result?: MetricResult[];

  // 时序结果
  series?: MetricSeries[];
}

interface MetricResult {
  labels: Record<string, string>;
  value: number;
}

interface MetricSeries {
  labels: Record<string, string>;
  values: Array<[timestamp: number, value: number]>;
}
```

### 3.3 API 端点

```
POST /api/admin/metrics/query
```

---

## 四、查询示例

### 4.1 Overview Tab - 总请求数

```json
{
  "metric": "orthic_requests_total",
  "aggregation": "sum",
  "time_range": { "start": "2024-01-01T00:00:00Z", "end": "2024-01-02T00:00:00Z" }
}
```

响应:
```json
{
  "meta": { "metric": "orthic_requests_total", "aggregation": "sum" },
  "result": [{ "labels": {}, "value": 1234567 }]
}
```

### 4.2 Overview Tab - 请求趋势 (时序)

```json
{
  "metric": "orthic_requests_total",
  "aggregation": "sum",
  "time_range": { "start": "2024-01-01T00:00:00Z", "end": "2024-01-02T00:00:00Z" },
  "step": "1h"
}
```

响应:
```json
{
  "meta": { "metric": "orthic_requests_total", "aggregation": "sum", "step": "1h" },
  "series": [{
    "labels": {},
    "values": [
      [1704067200000, 50000],
      [1704070800000, 52000],
      [1704074400000, 48000]
    ]
  }]
}
```

### 4.3 Providers Tab - 按 Provider 的 QPS

```json
{
  "metric": "orthic_requests_total",
  "aggregation": "rate",
  "group_by": ["provider"],
  "time_range": { "start": "2024-01-01T00:00:00Z", "end": "2024-01-02T00:00:00Z" },
  "step": "1h"
}
```

响应:
```json
{
  "meta": { "metric": "orthic_requests_total", "aggregation": "rate", "group_by": ["provider"], "step": "1h" },
  "series": [
    {
      "labels": { "provider": "openai" },
      "values": [[1704067200000, 12.5], [1704070800000, 13.2]]
    },
    {
      "labels": { "provider": "anthropic" },
      "values": [[1704067200000, 8.3], [1704070800000, 9.1]]
    }
  ]
}
```

### 4.4 Providers Tab - P99 延迟 (按 Provider)

```json
{
  "metric": "orthic_request_duration_seconds",
  "aggregation": "p99",
  "group_by": ["provider"],
  "time_range": { "start": "2024-01-01T00:00:00Z", "end": "2024-01-02T00:00:00Z" },
  "step": "1h"
}
```

### 4.5 Errors Tab - 错误按类型分布

```json
{
  "metric": "orthic_errors_total",
  "aggregation": "sum",
  "group_by": ["error_type"],
  "time_range": { "start": "2024-01-01T00:00:00Z", "end": "2024-01-02T00:00:00Z" }
}
```

响应:
```json
{
  "meta": { "metric": "orthic_errors_total", "aggregation": "sum", "group_by": ["error_type"] },
  "result": [
    { "labels": { "error_type": "rate_limit" }, "value": 1234 },
    { "labels": { "error_type": "timeout" }, "value": 567 },
    { "labels": { "error_type": "auth_error" }, "value": 89 }
  ]
}
```

### 4.6 API Keys Tab - 按 Key 的 Token 使用

```json
{
  "metric": "orthic_tokens_total",
  "aggregation": "sum",
  "group_by": ["api_key_id", "direction"],
  "time_range": { "start": "2024-01-01T00:00:00Z", "end": "2024-01-02T00:00:00Z" }
}
```

---

## 五、前端数据流设计

### 5.1 统一 Hook

```typescript
// 核心 Hook - 所有指标查询的统一入口
function useMetrics(query: MetricsQuery): {
  data: MetricsResponse | undefined;
  isLoading: boolean;
  error: Error | null;
}

// 便捷 Hook - 常用查询封装
function useMetricValue(metric: string, aggregation: string, filters?: Record<string, string>): number | null;
function useMetricSeries(metric: string, aggregation: string, groupBy?: string[], step?: string): MetricSeries[];
function useMetricBreakdown(metric: string, aggregation: string, groupBy: string): MetricResult[];
```

### 5.2 组件抽象

```typescript
// 通用指标卡片
interface MetricCardProps {
  title: string;
  query: MetricsQuery;
  format?: 'number' | 'percent' | 'cost' | 'latency' | 'bytes';
  trend?: boolean;  // 显示环比
}

// 通用时序图表
interface TimeSeriesChartProps {
  title: string;
  query: MetricsQuery;
  chartType: 'line' | 'area' | 'bar';
  stacked?: boolean;
}

// 通用分布图表
interface BreakdownChartProps {
  title: string;
  query: MetricsQuery;
  chartType: 'pie' | 'donut' | 'horizontal-bar' | 'treemap';
}

// 通用表格
interface MetricTableProps {
  title: string;
  queries: Array<{ key: string; query: MetricsQuery; format?: string }>;
  columns: Array<{ key: string; label: string }>;
}
```

### 5.3 Tab 配置化

```typescript
// Overview Tab 配置
const overviewConfig = {
  cards: [
    { title: 'Total Requests', query: { metric: 'orthic_requests_total', aggregation: 'sum' }, format: 'number' },
    { title: 'Success Rate', query: { metric: 'orthic_requests_total', aggregation: 'sum', filters: { status: 'success' } }, format: 'percent', compareWith: 'orthic_requests_total' },
    { title: 'Total Tokens', query: { metric: 'orthic_tokens_total', aggregation: 'sum' }, format: 'number' },
    { title: 'Total Cost', query: { metric: 'orthic_cost_total', aggregation: 'sum' }, format: 'cost' },
  ],
  charts: [
    { title: 'Request Trend', query: { metric: 'orthic_requests_total', aggregation: 'sum', step: '1h' }, chartType: 'area' },
    { title: 'Token Usage', query: { metric: 'orthic_tokens_total', aggregation: 'sum', group_by: ['direction'], step: '1h' }, chartType: 'area', stacked: true },
  ]
};

// Providers Tab 配置
const providersConfig = {
  cards: [
    { title: 'Providers', query: { metric: 'orthic_requests_total', aggregation: 'count', group_by: ['provider'] }, format: 'number' },
    // ...
  ],
  charts: [
    { title: 'QPS by Provider', query: { metric: 'orthic_requests_total', aggregation: 'rate', group_by: ['provider'], step: '1h' }, chartType: 'line' },
    { title: 'P99 Latency by Provider', query: { metric: 'orthic_request_duration_seconds', aggregation: 'p99', group_by: ['provider'], step: '1h' }, chartType: 'line' },
    // ...
  ]
};
```

---

## 六、Explorer Tab 设计

### 6.1 Explorer 配置

```typescript
interface ExplorerState {
  // 指标选择
  metric: string;

  // 聚合方式
  aggregation: 'sum' | 'avg' | 'max' | 'min' | 'rate' | 'p50' | 'p90' | 'p95' | 'p99';

  // 分组维度
  groupBy: string[];

  // 过滤条件
  filters: Record<string, string[]>;

  // 时间范围
  timeRange: TimeRange;

  // 时间粒度
  step: string;

  // 可视化类型
  visualization: 'line' | 'area' | 'bar' | 'stacked-bar' | 'pie' | 'table' | 'heatmap';

  // 显示选项
  displayOptions: {
    title?: string;
    showLegend: boolean;
    showGrid: boolean;
    yAxisMin?: number;
    yAxisMax?: number;
  };
}
```

### 6.2 Explorer 功能

1. **指标选择器**: 下拉选择可用指标
2. **聚合方式**: 选择 sum/avg/rate/percentiles
3. **维度选择**: 多选 group_by 维度
4. **过滤器**: 按标签值过滤
5. **时间范围**: 选择时间区间
6. **可视化选择**: 选择图表类型
7. **保存视图**: 保存当前配置为自定义视图
8. **分享**: 生成可分享的 URL

---

## 七、后端实现建议

### 7.1 数据采集

```
Gateway Request
     │
     ▼
┌─────────────────┐
│  Pipeline       │
│  Context        │ ──► 记录: provider, model, route_id, api_key_id
│                 │ ──► 记录: latency, tokens, cost, status
└─────────────────┘
     │
     ▼
┌─────────────────┐
│  Metrics        │
│  Collector      │ ──► 实时更新 Counter/Histogram
└─────────────────┘
     │
     ├──► Prometheus (可选)
     │
     └──► TimescaleDB / ClickHouse (持久化)
```

### 7.2 存储方案

**Option A: TimescaleDB (PostgreSQL 扩展)**
```sql
CREATE TABLE metrics (
    time        TIMESTAMPTZ NOT NULL,
    metric_name TEXT NOT NULL,
    labels      JSONB NOT NULL,
    value       DOUBLE PRECISION NOT NULL
);

SELECT create_hypertable('metrics', 'time');
CREATE INDEX ON metrics (metric_name, time DESC);
CREATE INDEX ON metrics USING GIN (labels);
```

**Option B: 使用现有 usage_records 表 + 实时聚合**
```sql
-- 已有的 usage_records 可以作为原始数据
-- 通过视图/物化视图提供指标查询

CREATE MATERIALIZED VIEW metrics_hourly AS
SELECT
    date_trunc('hour', created_at) as time,
    provider,
    model,
    route_id,
    api_key_id,
    status,
    COUNT(*) as request_count,
    SUM(input_tokens) as input_tokens,
    SUM(output_tokens) as output_tokens,
    SUM(total_cost) as total_cost,
    AVG(latency_ms) as avg_latency,
    percentile_cont(0.50) WITHIN GROUP (ORDER BY latency_ms) as p50_latency,
    percentile_cont(0.90) WITHIN GROUP (ORDER BY latency_ms) as p90_latency,
    percentile_cont(0.95) WITHIN GROUP (ORDER BY latency_ms) as p95_latency,
    percentile_cont(0.99) WITHIN GROUP (ORDER BY latency_ms) as p99_latency
FROM usage_records
GROUP BY 1, 2, 3, 4, 5, 6;
```

### 7.3 查询服务

```rust
// Rust 伪代码
pub async fn query_metrics(
    pool: &PgPool,
    query: MetricsQuery,
) -> Result<MetricsResponse> {
    let sql = build_sql(&query);

    match query.step {
        Some(step) => {
            // 时序查询
            let series = sqlx::query(&sql)
                .fetch_all(pool)
                .await?
                .into_iter()
                .group_by(|r| r.labels.clone())
                .map(|(labels, rows)| MetricSeries {
                    labels,
                    values: rows.map(|r| (r.time, r.value)).collect(),
                })
                .collect();
            Ok(MetricsResponse { series: Some(series), ..Default::default() })
        }
        None => {
            // 聚合查询
            let result = sqlx::query(&sql)
                .fetch_all(pool)
                .await?
                .into_iter()
                .map(|r| MetricResult { labels: r.labels, value: r.value })
                .collect();
            Ok(MetricsResponse { result: Some(result), ..Default::default() })
        }
    }
}
```

---

## 八、迁移计划

### Phase 1: 后端统一 API
1. 定义 `MetricsQuery` 和 `MetricsResponse` 结构
2. 实现 `POST /api/admin/metrics/query` 端点
3. 基于现有 `usage_records` 实现查询

### Phase 2: 前端 Hook 抽象
1. 实现 `useMetrics` 核心 Hook
2. 实现通用组件 (MetricCard, TimeSeriesChart, BreakdownChart)
3. 保持现有 Tab 功能不变，内部切换到新数据源

### Phase 3: Tab 配置化
1. 将各 Tab 的硬编码逻辑改为配置驱动
2. 统一数据处理逻辑

### Phase 4: Explorer 增强
1. 实现完整的 Explorer 功能
2. 支持保存/分享自定义视图

---

## 九、与 Prometheus 对比

| 特性 | Prometheus | Orthic Metrics |
|------|------------|----------------|
| 查询语言 | PromQL | 简化的 JSON Query |
| 存储 | 本地 TSDB | PostgreSQL / TimescaleDB |
| 标签 | 原生支持 | JSONB 存储 |
| 聚合 | 丰富的函数 | 常用聚合 (sum/avg/rate/percentiles) |
| 实时性 | 秒级 | 分钟级 (可优化) |
| 集成 | 需要额外部署 | 内置 |

**优势**:
- 无需额外部署 Prometheus
- 与业务数据在同一数据库,支持 JOIN
- 简化的查询接口,降低学习成本

**劣势**:
- 查询性能可能不如专业 TSDB
- 功能不如 PromQL 丰富

---

## 十、总结

通过统一的指标数据模型:

1. **数据源收敛**: 所有指标通过 `POST /metrics/query` 获取
2. **组件复用**: 通用组件 + 配置驱动
3. **Explorer 自由度**: 完全自定义的指标探索
4. **扩展性**: 新增指标只需定义 metric name + labels
