# 审计日志

本文档介绍 Orthic Gateway 的审计日志功能。

## 概述

审计日志记录所有 LLM 请求的详细信息，用于：
- 合规审计
- 问题排查
- 用量分析
- 安全审计

## 日志内容

每条日志包含：

| 字段 | 描述 |
|------|------|
| `log_id` | 唯一日志 ID |
| `timestamp` | 请求时间 |
| `api_key_id` | 使用的 API Key |
| `route_id` | 路由 ID |
| `provider` | Provider 名称 |
| `model` | 模型名称 |
| `input_tokens` | 输入 Token 数 |
| `output_tokens` | 输出 Token 数 |
| `cost_cents` | 成本（美分） |
| `latency_ms` | 延迟（毫秒） |
| `status` | 状态 (success/error) |
| `error_code` | 错误码（如有） |
| `stream` | 是否流式 |
| `request_content` | 请求内容（可选） |
| `response_content` | 响应内容（可选） |

## 配置

### 日志级别

```yaml
logging:
  level: full  # none | minimal | full

# none:    不记录日志
# minimal: 仅记录元数据（不含内容）
# full:    记录完整内容
```

### 内容记录

```yaml
logging:
  include_content: true
  max_content_length: 10000  # 截断超长内容

  # 脱敏配置
  redact_pii: true           # 脱敏 PII
  redact_patterns:           # 自定义脱敏
    - pattern: "sk-[a-zA-Z0-9]+"
      replacement: "[API_KEY]"
```

### 保留策略

```yaml
logging:
  retention_days: 30         # 保留 30 天
  cleanup_schedule: "0 2 * * *"  # 每天凌晨 2 点清理
```

## 存储后端

### PostgreSQL（默认）

```yaml
logging:
  backend: postgresql
  # 使用与主数据库相同的连接
```

### 文件存储

```yaml
logging:
  backend: file
  file:
    path: /var/log/orthic/audit
    rotation: daily           # daily | hourly | size
    max_size_mb: 100
    max_files: 30
```

### ClickHouse（推荐大规模）

```yaml
logging:
  backend: clickhouse
  clickhouse:
    url: http://clickhouse:8123
    database: orthic
    table: chat_logs
```

## 查询日志

### 通过 Web Console

1. 登录 Web Console
2. 进入 **Logs** 页面
3. 使用筛选条件：
   - **时间范围**：选择开始和结束时间
   - **API Key**：按 Key 筛选
   - **Route**：按 Route 筛选
   - **状态**：success / error
4. 点击单条日志查看详情

### 日志字段

日志详情页包含以下信息：

```json
{
  "log_id": "log_abc123",
  "timestamp": "2024-01-15T10:30:00Z",
  "api_key_id": "key_xxx",
  "route_id": "route_xxx",
  "provider": "openai",
  "model": "gpt-4o",
  "input_tokens": 150,
  "output_tokens": 200,
  "cost_cents": 1.5,
  "latency_ms": 1200,
  "status": "success",
  "stream": false
}
```

### 日志导出

通过 Web Console 的 **Logs** 页面：

1. 设置筛选条件
2. 点击 **导出** 按钮
3. 选择格式：CSV 或 JSON Lines
4. 下载导出文件

## 合规要求

### GDPR

```yaml
logging:
  gdpr:
    enabled: true
    anonymize_ip: true
    deletion_on_request: true  # 支持用户删除请求
```

### SOC 2

```yaml
logging:
  soc2:
    integrity_hash: true       # 日志完整性哈希
    tamper_detection: true     # 篡改检测
```

### 日志加密

```yaml
logging:
  encryption:
    enabled: true
    key_source: kms
    kms_key_id: arn:aws:kms:xxx
```

## 告警配置

### 异常检测

```yaml
logging:
  alerts:
    # 高错误率
    - name: high_error_rate
      condition: error_rate > 0.1
      window: 5m
      action: notify

    # 异常用量
    - name: unusual_usage
      condition: requests > 10x_average
      window: 1h
      action: notify

    # 敏感内容
    - name: sensitive_content
      condition: pii_detected
      action: block_and_notify
```

### 通知渠道

```yaml
logging:
  notifications:
    - type: webhook
      url: https://hooks.slack.com/xxx
    - type: email
      recipients:
        - security@example.com
```

## 性能考虑

### 异步写入

```yaml
logging:
  async:
    enabled: true
    buffer_size: 1000
    flush_interval_ms: 1000
```

### 采样

```yaml
logging:
  sampling:
    enabled: true
    rate: 0.1  # 记录 10% 的请求
    always_log:
      - status: error       # 错误请求全记录
      - latency_gt_ms: 5000 # 慢请求全记录
```

## 下一步

- [指标系统](./metrics.md) - Prometheus 指标
- [分布式追踪](./tracing.md) - OpenTelemetry 追踪
- [内容防护](../security/guardrails.md) - 日志脱敏
