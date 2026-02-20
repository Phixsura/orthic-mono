# 指标系统

本文档介绍 Orthic Gateway 的指标收集和监控系统。

## 概述

Orthic 提供 42+ 个业务指标，支持：
- Prometheus 原生格式
- OpenTelemetry (OTLP) 导出
- 多维度标签过滤

## 指标端点

```bash
# Prometheus 格式
curl http://gateway:9090/metrics

# OTLP 导出到 Collector
OTEL_EXPORTER_OTLP_ENDPOINT=http://collector:4317
```

## 核心指标

### 请求指标

| 指标 | 类型 | 描述 |
|------|------|------|
| `orthic_gateway_requests_total` | Counter | 总请求数 |
| `orthic_gateway_request_duration_seconds` | Histogram | 请求延迟 |
| `orthic_active_connections` | Gauge | 活跃连接数 |

### Token 指标

| 指标 | 类型 | 描述 |
|------|------|------|
| `orthic_tokens_total` | Counter | Token 总数 |
| `orthic_input_tokens_total` | Counter | 输入 Token 数 |
| `orthic_output_tokens_total` | Counter | 输出 Token 数 |

### 成本指标

| 指标 | 类型 | 描述 |
|------|------|------|
| `orthic_gateway_cost_total` | Counter | 总成本（微美分） |
| `orthic_credit_balance` | Gauge | 信用余额 |

### 错误指标

| 指标 | 类型 | 描述 |
|------|------|------|
| `orthic_errors_total` | Counter | 错误总数 |
| `orthic_rate_limit_total` | Counter | 限流次数 |

## 标签维度

所有指标支持以下标签过滤：

| 标签 | 描述 | 示例 |
|------|------|------|
| `provider` | Provider 名称 | `openai`, `anthropic` |
| `model` | 模型名称 | `gpt-4o`, `claude-3-opus` |
| `route_id` | Route ID | `route_xxx` |
| `api_key_id` | API Key ID | `key_xxx` |
| `status` | 状态 | `success`, `error` |
| `status_code` | HTTP 状态码 | `200`, `429` |
| `error_type` | 错误类型 | `timeout`, `rate_limit` |
| `stream` | 是否流式 | `true`, `false` |

## 配置

### Prometheus 导出

```yaml
metrics:
  enabled: true
  port: 9090
  path: /metrics
```

### OTLP 导出

```yaml
metrics:
  otlp:
    enabled: true
    endpoint: http://collector:4317
    interval_seconds: 15
```

### 双导出

```yaml
metrics:
  prometheus:
    enabled: true
    port: 9090
  otlp:
    enabled: true
    endpoint: http://collector:4317
```

## 常用查询

### PromQL 示例

```promql
# QPS
rate(orthic_gateway_requests_total[5m])

# 成功率
sum(rate(orthic_gateway_requests_total{status="success"}[5m]))
/
sum(rate(orthic_gateway_requests_total[5m]))

# P99 延迟
histogram_quantile(0.99, rate(orthic_gateway_request_duration_seconds_bucket[5m]))

# 按 Provider 统计请求数
sum by (provider) (rate(orthic_gateway_requests_total[5m]))

# 按 Route 统计成本
sum by (route_id) (increase(orthic_gateway_cost_total[24h]))

# 错误率 > 5% 的 Route
(
  sum by (route_id) (rate(orthic_errors_total[5m]))
  /
  sum by (route_id) (rate(orthic_gateway_requests_total[5m]))
) > 0.05
```

### Dashboard 指标

| Tab | 指标 | 数据源 |
|-----|------|--------|
| Overview | QPS, 成功率, P50/P99, Token, 成本 | Prometheus |
| Routes | 各 Route 的请求数、延迟、成本 | Prometheus + PostgreSQL |
| API Keys | 各 Key 的使用量、配额消耗 | Prometheus + PostgreSQL |
| Providers | Provider 可用性、错误分布 | Prometheus |
| Errors | 错误类型分布、错误趋势 | Prometheus |
| Costs | 日成本、成本趋势、预算使用 | PostgreSQL |

## Grafana Dashboard

### 导入预置 Dashboard

```bash
# 下载 Dashboard JSON
curl -O https://raw.githubusercontent.com/anthropics/orthic/main/deploy/grafana/dashboards/orthic-overview.json

# 通过 Grafana API 导入
curl -X POST http://grafana:3000/api/dashboards/db \
  -H "Content-Type: application/json" \
  -d @orthic-overview.json
```

### 预置面板

**Overview 面板**：
- QPS 趋势图
- 延迟分位数（P50/P95/P99）
- 成功率趋势
- Token 使用量
- 成本趋势

**Provider 面板**：
- 各 Provider 请求分布
- Provider 可用性
- 错误类型分布
- 延迟对比

## 告警规则

### Prometheus Alerting Rules

```yaml
groups:
  - name: orthic
    rules:
      # 高错误率
      - alert: HighErrorRate
        expr: |
          sum(rate(orthic_errors_total[5m]))
          /
          sum(rate(orthic_gateway_requests_total[5m]))
          > 0.05
        for: 5m
        labels:
          severity: warning
        annotations:
          summary: "Error rate > 5%"

      # P99 延迟过高
      - alert: HighLatency
        expr: |
          histogram_quantile(0.99, rate(orthic_gateway_request_duration_seconds_bucket[5m]))
          > 10
        for: 5m
        labels:
          severity: warning
        annotations:
          summary: "P99 latency > 10s"

      # 配额即将耗尽
      - alert: QuotaAlmostExhausted
        expr: |
          orthic_quota_remaining / orthic_quota_limit < 0.1
        labels:
          severity: warning
        annotations:
          summary: "Quota < 10% remaining"
```

## 合成流量

使用合成流量测试时，通过标签区分：

```yaml
metrics:
  synthetic_label: true  # 添加 synthetic=true/false 标签
```

```promql
# 排除合成流量
rate(orthic_gateway_requests_total{synthetic="false"}[5m])

# 仅合成流量
rate(orthic_gateway_requests_total{synthetic="true"}[5m])
```

## 下一步

- [审计日志](./logging.md) - 请求日志
- [分布式追踪](./tracing.md) - OpenTelemetry 追踪
- [配置参考](../../deployment/configuration.md) - 完整配置
