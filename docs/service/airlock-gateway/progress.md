# Airlock Gateway OTLP 集成实现进度

> 基于 [metrics.md](./metrics.md) 和 [otlp.md](./otlp.md) 的设计文档实现

## 总览

| 阶段 | 任务 | 状态 | 完成度 |
|------|------|------|--------|
| 1 | Telemetry 模块扩展 | ✅ 已完成 | 100% |
| 2 | Gateway 集成 | ✅ 已完成 | 100% |
| 3 | Console API 扩展 | ✅ 已完成 | 100% |
| 4 | 前端 Dashboard | ✅ 已完成 | 100% |
| 5 | 部署配置 | ✅ 已完成 | 100% |

---

## 阶段 1: Telemetry 模块扩展 ✅

### 1.1 扩展 orthic-telemetry 依赖 ✅

**文件**: `crates/orthic-telemetry/Cargo.toml`

- [x] 添加 OTLP metrics 导出支持
- [x] 确保 `otel` feature 包含完整功能

### 1.2 添加 synthetic 标签支持 ✅

**文件**: `crates/orthic-telemetry/src/metrics.rs`

- [x] 修改 `RequestLabels` 添加 `synthetic: bool` 字段
- [x] 修改所有 `record_*` 函数支持 synthetic 标签
- [x] 添加 `record_tokens_with_labels()` 函数

### 1.3 添加 GenAI 语义约定 Span ✅

**文件**: `crates/orthic-telemetry/src/spans.rs` (新建)

- [x] 创建 `RequestSpan` 结构体
- [x] 实现 OpenTelemetry GenAI 语义约定属性
- [x] 添加 Airlock 自定义属性 (route_id, api_key_id, etc.)
- [x] `SpanContext` builder pattern for request context

### 1.4 OTLP Metrics 导出器 ✅

**文件**: `crates/orthic-telemetry/src/otel.rs`

- [x] 添加 `OtelMetricsConfig` 配置结构体
- [x] 添加 `init_otel_metrics()` 函数
- [x] 添加 `init_metrics_otlp()` 便捷函数
- [x] 配置 PeriodicReader 定期导出 (默认 15 秒)
- [x] 支持 Prometheus + OTLP 双导出
- [x] 添加 `shutdown_otel_metrics()` 优雅关闭

---

## 阶段 2: Gateway 集成 ✅

### 2.1 Pipeline 指标记录 ✅

**文件**: `crates/airlock-gateway/src/pipeline/handlers/usage.rs`

- [x] 修改 `UsageHandler` 检查 `is_synthetic` 标志
- [x] Synthetic 流量: 只记录 Prometheus Metrics，不写 PostgreSQL
- [x] Real 流量: 同时记录 Prometheus + PostgreSQL
- [x] `build_labels()` helper for RequestLabels

### 2.2 PipelineContext Synthetic 支持 ✅

**文件**: `crates/airlock-gateway/src/pipeline/dag/context.rs`

- [x] 添加 `is_synthetic: AtomicBool` 字段
- [x] 添加 `is_synthetic()` 访问器
- [x] 添加 `set_synthetic()` 设置器

### 2.3 Forwarder 指标 ✅

**文件**: `crates/airlock-gateway/src/forwarder.rs`

- [x] 添加 `record_provider_metrics()` 方法
- [x] 记录 Provider 级别请求数和延迟
- [x] 记录 Provider 错误类型 (timeout, rate_limit, auth, unavailable, request)
- [x] Mock Provider 响应时也记录指标

---

## 阶段 3: Console API 扩展 ✅

### 3.1 Prometheus 客户端 ✅

**文件**: `crates/orthic-console/src/service/prometheus.rs` (新建)

- [x] 创建 `PrometheusClient` 结构体
- [x] 实现 PromQL `query()` 方法
- [x] 添加 `get_p50_latency()`, `get_p99_latency()` 预定义查询
- [x] 添加 `get_qps()`, `get_success_rate()` 查询
- [x] 添加 `get_realtime_metrics()` 并行查询
- [x] 添加 `get_route_breakdown()`, `get_error_breakdown()` 聚合查询
- [x] 支持 synthetic 流量过滤

### 3.2 MetricsService 混合查询 ✅

**文件**: `crates/orthic-console/src/service/metrics.rs` (新建)

- [x] 创建 `MetricsOverview` 结构体 (Prometheus + PostgreSQL)
- [x] 创建 `RouteMetrics`, `ApiKeyMetrics`, `ProviderMetrics` 结构体
- [x] 创建 `ErrorBreakdown` 结构体
- [x] 实现 `get_overview()` 并行查询
- [x] 实现 `get_route_breakdown()` 混合数据

### 3.3 API 路由扩展 ✅

**文件**: `crates/orthic-console/src/api/metrics.rs` (新建)

- [x] 添加 `GET /metrics/overview` 端点
- [x] 添加 `GET /metrics/routes` 端点
- [x] 添加 `GET /metrics/errors` 端点
- [x] 添加 `PrometheusConfig` 配置支持

---

## 阶段 4: 前端 Dashboard ✅

### 4.1 API 客户端更新 ✅

**文件**: `apps/orthic-dashboard/src/api/metrics.ts` (新建)

- [x] 创建 `metricsApi` 客户端对象
- [x] 添加 `getOverview()` 实时+历史指标查询
- [x] 添加 `getRoutes()` 路由级别指标查询
- [x] 添加 `getErrors()` 错误分布查询
- [x] 完整的 TypeScript 类型定义

### 4.2 Metrics 页面更新 ✅

**文件**: `apps/orthic-dashboard/src/pages/Metrics.tsx`

- [x] Overview Tab: 实时 QPS/P50/P99/成功率 + 历史请求数/Tokens/成本
- [x] Routes Tab: 路由级别 QPS/成功率/P99 + 请求数/Tokens/成本
- [x] API Keys Tab: Key 级别指标 (使用 PostgreSQL 数据)
- [x] Providers Tab: Provider 级别指标 (使用 PostgreSQL 数据)
- [x] Errors Tab: 错误类型分布 (Prometheus + 回退 mock)
- [x] Costs Tab: 成本分析 (PostgreSQL 数据)

### 4.3 实时更新 ✅

**文件**: `apps/orthic-dashboard/src/hooks/useRealtimeMetrics.ts` (新建)

- [x] 实现 10 秒轮询获取实时数据
- [x] `useRealtimeMetricsOverview()` hook
- [x] `useRealtimeRouteMetrics()` hook
- [x] `useRealtimeErrorBreakdown()` hook
- [x] 支持 synthetic 流量筛选

---

## 阶段 5: 部署配置 ✅

### 5.1 OTel Collector 配置 ✅

**文件**: `deploy/docker/otel-collector.yaml` (新建)

- [x] 配置 OTLP receivers (gRPC 4317, HTTP 4318)
- [x] 配置 Prometheus exporter (8889)
- [x] 配置 Jaeger exporter (OTLP to Jaeger)
- [x] 添加 processors (memory_limiter, batch, resource)

### 5.2 Docker Compose 更新 ✅

**文件**: `deploy/docker/docker-compose.yaml`

- [x] 添加 otel-collector 服务
- [x] 添加 prometheus 服务
- [x] 添加 jaeger 服务
- [x] 添加 grafana 服务
- [x] 配置服务依赖和健康检查
- [x] 配置 Gateway OTLP 环境变量
- [x] 配置 Console Prometheus URL

### 5.3 Helm Chart 更新 ✅

**文件**: `deploy/helm/orthic/values.yaml`

- [x] 添加 observability 配置节
- [x] 配置 OTLP endpoint 和 serviceName
- [x] 配置 Prometheus URL 和 metricsPort
- [x] 配置 Jaeger endpoint

**文件**: `deploy/helm/orthic/templates/gateway-deployment.yaml`

- [x] 添加 metrics port 暴露
- [x] 添加 OTEL_EXPORTER_OTLP_ENDPOINT 环境变量
- [x] 添加 OTEL_SERVICE_NAME 环境变量
- [x] 添加 OTEL_RESOURCE_ATTRIBUTES 环境变量
- [x] 添加 METRICS_PORT 环境变量

**文件**: `deploy/helm/orthic/templates/gateway-service.yaml`

- [x] 添加 metrics port (9090) 到 Service

**文件**: `deploy/helm/orthic/templates/console-deployment.yaml`

- [x] 添加 CONSOLE_PROMETHEUS__URL 环境变量

**文件**: `deploy/helm/orthic/templates/servicemonitor.yaml` (新建)

- [x] 创建 Prometheus Operator ServiceMonitor 资源
- [x] 配置 selector 和 endpoints
- [x] 支持自定义 interval、scrapeTimeout、labels

---

## 42 个派生指标覆盖检查

### Overview Tab (8 个)

| # | 指标 | 来源 | 实现状态 |
|---|------|------|----------|
| 1 | 总请求数 | PostgreSQL | ✅ |
| 2 | QPS | Prometheus | ✅ |
| 3 | 成功率 | Prometheus | ✅ |
| 4 | P50 延迟 | Prometheus | ✅ |
| 5 | P99 延迟 | Prometheus | ✅ |
| 6 | 总 Token 数 | PostgreSQL | ✅ |
| 7 | 总成本 | PostgreSQL | ✅ |
| 8 | 活跃连接 | Prometheus | ✅ |

### Routes Tab (8 个)

| # | 指标 | 来源 | 实现状态 |
|---|------|------|----------|
| 9 | Route 请求数 | PostgreSQL | ✅ |
| 10 | Route 成功率 | Prometheus | ✅ |
| 11 | Route P99 延迟 | Prometheus | ✅ |
| 12 | Route Token 数 | PostgreSQL | ✅ |
| 13 | Route 成本 | PostgreSQL | ✅ |
| 14 | Route 错误分布 | Prometheus | ✅ `get_route_error_breakdown()` |
| 15 | Route 配额使用 | Prometheus | ✅ `get_route_quota_usage()` |
| 16 | Route 流式比例 | Prometheus | ✅ `get_route_streaming_ratio()` |

### API Keys Tab (8 个)

| # | 指标 | 来源 | 实现状态 |
|---|------|------|----------|
| 17 | Key 请求数 | Prometheus | ✅ `get_api_key_breakdown()` |
| 18 | Key 成功率 | Prometheus | ✅ `get_api_key_success_rate()` |
| 19 | Key P99 延迟 | Prometheus | ✅ `get_api_key_p99_latency()` |
| 20 | Key Token 数 | PostgreSQL | ✅ (from usage records) |
| 21 | Key 成本 | PostgreSQL | ✅ (from usage records) |
| 22 | Key 配额使用 | Prometheus | ✅ (via route_id → key mapping) |
| 23 | Key 超限次数 | Prometheus | ✅ `get_api_key_quota_exceeded()` |
| 24 | 活跃 Key 数 | Prometheus | ✅ `get_active_api_keys_count()` |

### Providers Tab (8 个)

| # | 指标 | 来源 | 实现状态 |
|---|------|------|----------|
| 25 | Provider 请求数 | Prometheus | ✅ `get_provider_breakdown()` |
| 26 | Provider 成功率 | Prometheus | ✅ `get_provider_success_rate()` |
| 27 | Provider P99 延迟 | Prometheus | ✅ `get_provider_p99_latency()` |
| 28 | Provider 错误率 | Prometheus | ✅ (1 - success_rate) |
| 29 | Provider 错误分布 | Prometheus | ✅ `get_provider_error_breakdown()` |
| 30 | Model 请求分布 | Prometheus | ✅ `get_provider_model_distribution()` |
| 31 | Model 成本 | PostgreSQL | ✅ (from usage_costs) |
| 32 | Provider 可用性 | Prometheus | ✅ (success_rate as availability) |

### Errors Tab (6 个)

| # | 指标 | 来源 | 实现状态 |
|---|------|------|----------|
| 33 | 总错误数 | Prometheus | ✅ |
| 34 | 错误率趋势 | Prometheus | ✅ `get_error_rate_trend()` |
| 35 | 错误类型分布 | Prometheus | ✅ |
| 36 | Timeout 错误 | Prometheus | ✅ |
| 37 | Rate Limit 错误 | Prometheus | ✅ |
| 38 | Auth 错误 | Prometheus | ✅ |

### Costs Tab (4 个)

| # | 指标 | 来源 | 实现状态 |
|---|------|------|----------|
| 39 | 日成本 | PostgreSQL | ✅ |
| 40 | 成本趋势 | PostgreSQL | ✅ |
| 41 | 信用余额 | Prometheus | ✅ `get_credit_balance()` |
| 42 | Token 单价 | PostgreSQL | ✅ |

---

## 更新日志

### 2026-01-09 (全部完成 - 42/42 指标)

- ✅ 完成 OTLP Metrics 导出器:
  - 添加 `OtelMetricsConfig` 配置结构体
  - 添加 `init_otel_metrics()` 和 `init_metrics_otlp()` 函数
  - 支持 PeriodicReader 定期导出到 OTLP endpoint
  - 支持 Prometheus + OTLP 双导出

- ✅ 完成 Forwarder Provider 指标:
  - 添加 `record_provider_metrics()` 方法
  - 记录 Provider 请求数、延迟、错误类型
  - Mock Provider 也记录指标

- ✅ 完成 Prometheus Client 扩展:
  - API Key 指标: breakdown, qps, success_rate, p99_latency, quota_exceeded, active_count
  - Provider 指标: breakdown, qps, success_rate, p99_latency, error_count, error_breakdown, model_distribution
  - Route 指标: streaming_ratio, quota_usage, error_breakdown
  - 错误趋势: get_error_rate_trend()
  - 信用指标: get_credit_balance(), get_credit_consumed()

- 🎉 42/42 派生指标全部实现 (100%)

### 2026-01-09 (阶段 5 完成)

- ✅ 完成阶段 5: 部署配置
  - 创建 `deploy/docker/otel-collector.yaml` OTel Collector 配置
  - 创建 `deploy/docker/prometheus.yaml` Prometheus 配置
  - 更新 Docker Compose 添加完整可观测性栈 (OTel Collector, Prometheus, Jaeger, Grafana)
  - 更新 Helm Chart values.yaml 添加 observability 配置节
  - 更新 gateway-deployment.yaml 添加 OTLP 环境变量
  - 更新 gateway-service.yaml 暴露 metrics 端口
  - 更新 console-deployment.yaml 添加 Prometheus URL
  - 创建 servicemonitor.yaml 支持 Prometheus Operator

### 2026-01-09 (Bug 修复与完善)

- 🐛 修复 `prometheus.rs`:
  - `streaming_requests` 现在正确查询 `airlock_stream_connections` 指标
  - 之前写死为 0，现在并行查询 Prometheus
- 🐛 修复 `metrics.rs` QPS 计算:
  - 使用 `parse_time_range_to_seconds()` 动态解析时间范围
  - 之前硬编码 300 秒，现在正确处理 5m/1h/24h/7d 等格式
- ✅ 添加 Route Name Lookup:
  - `MetricsService.lookup_route_names()` 批量查询路由名称
  - `get_route_breakdown()` 现在返回 `route_name` 字段
- 🔧 修复测试代码:
  - 更新 `usage.rs` 测试以匹配新的结构体字段
  - 添加 `test_parse_time_range_to_seconds` 测试

### 2026-01-09 (续)

- ✅ 完成阶段 4: 前端 Dashboard
  - 创建 `apps/orthic-dashboard/src/api/metrics.ts` API 客户端
  - 创建 `apps/orthic-dashboard/src/hooks/useRealtimeMetrics.ts` 轮询 hooks
  - 更新 `Metrics.tsx` 显示实时 QPS/P50/P99/成功率
  - Routes Tab 新增 QPS/成功率/P99 列
  - Errors Tab 使用 Prometheus API 数据
- 🔄 26/42 指标已实现 (62%)

### 2026-01-09

- ✅ 创建 progress.md 进度跟踪文件
- ✅ 完成阶段 1: Telemetry 模块扩展
- ✅ 完成阶段 2: Gateway 集成
- ✅ 完成阶段 3: Console API 扩展
