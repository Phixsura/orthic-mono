# 审计日志配置

本指南介绍如何配置 Orthic Gateway 的审计日志功能。

## 概述

审计日志记录所有 API 请求的详细信息，用于：

- 合规审计
- 安全分析
- 使用统计
- 问题排查

## 配置选项

```yaml
audit:
  # 启用审计日志
  enabled: true

  # 写入模式
  write_mode: guaranteed  # best_effort | guaranteed

  # 输出目标
  output: database  # stdout | file | database

  # 文件输出配置（仅 output = "file" 时生效）
  file_path: "/var/log/orthic/audit.log"

  # 异步写入缓冲区大小
  buffer_size: 1000

  # 刷新间隔（毫秒）
  flush_interval_ms: 1000
```

## 写入模式

### best_effort（最佳努力）

非阻塞写入，缓冲区满时丢弃。

```yaml
audit:
  write_mode: best_effort
  buffer_size: 10000  # 增大缓冲区减少丢失
```

**适用场景**：
- 高吞吐量环境
- 可接受少量日志丢失
- 性能优先

### guaranteed（保证写入）

阻塞直到写入成功，不丢失日志。

```yaml
audit:
  write_mode: guaranteed
```

**适用场景**：
- 合规要求严格
- 审计完整性优先
- 低延迟不是首要考虑

## 输出目标

### stdout（标准输出）

适合容器化部署，配合日志收集系统。

```yaml
audit:
  output: stdout
```

输出格式（JSON）：

```json
{
  "timestamp": "2024-01-15T10:30:00Z",
  "log_id": "log_abc123",
  "event_type": "request",
  "api_key_id": "key_xxx",
  "endpoint_id": "ep_xxx",
  "model": "gpt-4",
  "input_tokens": 100,
  "output_tokens": 50,
  "latency_ms": 1200,
  "status": "success"
}
```

### file（文件）

写入本地文件，支持日志轮转。

```yaml
audit:
  output: file
  file_path: "/var/log/orthic/audit.log"
```

**日志轮转**（使用 logrotate）：

```
/var/log/orthic/audit.log {
    daily
    rotate 30
    compress
    delaycompress
    notifempty
    create 0640 orthic orthic
    postrotate
        systemctl reload orthic-gateway
    endscript
}
```

### database（数据库）

写入 PostgreSQL，支持查询和分析。

```yaml
audit:
  output: database
```

**表结构**：

```sql
CREATE TABLE audit_logs (
    id TEXT PRIMARY KEY,
    log_id TEXT NOT NULL,
    event_type TEXT NOT NULL,
    api_key_id TEXT,
    endpoint_id TEXT,
    organization_id TEXT,
    model TEXT,
    input_tokens INT,
    output_tokens INT,
    total_tokens INT,
    latency_ms INT,
    status TEXT,
    error_code TEXT,
    error_message TEXT,
    request_metadata JSONB,
    created_at TIMESTAMPTZ DEFAULT NOW()
);

CREATE INDEX idx_audit_logs_api_key ON audit_logs(api_key_id, created_at);
CREATE INDEX idx_audit_logs_org ON audit_logs(organization_id, created_at);
CREATE INDEX idx_audit_logs_created ON audit_logs(created_at);
```

## 审计事件类型

| 事件类型 | 描述 |
|----------|------|
| `request` | API 请求完成 |
| `auth_failure` | 认证失败 |
| `quota_exceeded` | 配额超限 |
| `filter_blocked` | 内容过滤拦截 |
| `provider_error` | 上游 Provider 错误 |

## 查询审计日志

### 按 API Key 查询

```sql
SELECT log_id, model, input_tokens, output_tokens, latency_ms, status
FROM audit_logs
WHERE api_key_id = 'key_xxx'
  AND created_at > NOW() - INTERVAL '24 hours'
ORDER BY created_at DESC
LIMIT 100;
```

### 统计使用量

```sql
-- 按组织统计每日 Token 使用
SELECT
    organization_id,
    DATE(created_at) as date,
    SUM(total_tokens) as total_tokens,
    COUNT(*) as request_count
FROM audit_logs
WHERE created_at > NOW() - INTERVAL '7 days'
GROUP BY organization_id, DATE(created_at)
ORDER BY date DESC;
```

### 错误分析

```sql
-- 查看错误分布
SELECT
    error_code,
    COUNT(*) as count,
    AVG(latency_ms) as avg_latency
FROM audit_logs
WHERE status = 'error'
  AND created_at > NOW() - INTERVAL '24 hours'
GROUP BY error_code
ORDER BY count DESC;
```

## 性能调优

### 高吞吐量场景

```yaml
audit:
  write_mode: best_effort
  output: stdout  # 配合 Fluentd/Vector 收集
  buffer_size: 50000
  flush_interval_ms: 5000
```

### 合规优先场景

```yaml
audit:
  write_mode: guaranteed
  output: database
  buffer_size: 1000
  flush_interval_ms: 1000
```

## 日志采集架构

### 推荐架构（生产环境）

```
Orthic Gateway
    │ stdout (JSON)
    ▼
Fluentd/Vector/Filebeat
    │
    ▼
┌─────────────────────────────┐
│  Elasticsearch / ClickHouse │
└─────────────────────────────┘
    │
    ▼
Kibana / Grafana
```

### Docker Compose 示例

```yaml
services:
  orthic-gateway:
    image: orthic-gateway:latest
    environment:
      - ORTHIC__AUDIT__OUTPUT=stdout
    logging:
      driver: fluentd
      options:
        fluentd-address: localhost:24224
        tag: orthic.audit

  fluentd:
    image: fluent/fluentd:v1.16
    volumes:
      - ./fluent.conf:/fluentd/etc/fluent.conf
    ports:
      - "24224:24224"
```

## 敏感信息处理

审计日志默认**不记录**：
- 请求/响应内容（messages）
- API Key 明文
- 用户 PII 数据

如需记录内容用于调试：

```yaml
audit:
  # 注意：仅用于调试环境
  include_content: true  # 默认 false
  content_max_length: 1000  # 截断长度
```

## 监控指标

审计系统暴露以下指标：

```
# 审计日志写入总数
orthic_audit_events_total{event_type="request"}

# 审计日志丢弃数（best_effort 模式）
orthic_audit_dropped_total

# 写入延迟
orthic_audit_write_duration_seconds
```

## 配置参考

```yaml
audit:
  # 基础配置
  enabled: true
  write_mode: guaranteed
  output: database

  # 缓冲配置
  buffer_size: 1000
  flush_interval_ms: 1000

  # 文件输出配置
  # file_path: "/var/log/orthic/audit.log"

  # 内容配置（默认不记录内容）
  # include_content: false
  # content_max_length: 1000
```
