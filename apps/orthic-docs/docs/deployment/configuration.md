# 配置参考

本文档提供 Orthic Gateway 的完整配置参考。

## 配置来源

配置按以下优先级加载（高到低）：

1. **环境变量**：`ORTHIC__SERVER__PORT=8080`
2. **配置文件**：`--config config.yaml` 或 `ORTHIC_CONFIG`
3. **内置默认值**

## 环境变量格式

使用双下划线 `__` 表示嵌套：

```bash
# server.port = 8080
ORTHIC__SERVER__PORT=8080

# database.max_connections = 20
ORTHIC__DATABASE__MAX_CONNECTIONS=20
```

## 完整配置

### server

HTTP 服务器配置。

```yaml
server:
  # 监听端口
  port: 8080

  # 监听地址
  host: 0.0.0.0

  # 工作线程数（默认 CPU 核数）
  workers: 4

  # 请求超时（秒）
  request_timeout: 300

  # 最大请求体大小
  max_body_size: 10mb

  # 保活配置
  keep_alive:
    enabled: true
    timeout: 60

  # TLS 配置
  tls:
    enabled: false
    cert_path: /path/to/cert.pem
    key_path: /path/to/key.pem
```

| 参数 | 类型 | 默认值 | 描述 |
|------|------|--------|------|
| `port` | int | 8080 | 监听端口 |
| `host` | string | 0.0.0.0 | 监听地址 |
| `workers` | int | CPU 核数 | 工作线程数 |
| `request_timeout` | int | 300 | 请求超时（秒） |
| `max_body_size` | string | 10mb | 最大请求体大小 |

### database

PostgreSQL 数据库配置。

```yaml
database:
  # 连接字符串
  url: postgres://user:pass@host:5432/orthic

  # 连接池配置
  max_connections: 20
  min_connections: 5
  connect_timeout: 30
  idle_timeout: 600

  # SSL 配置
  ssl_mode: prefer  # disable | prefer | require | verify-ca | verify-full
  ssl_root_cert: /path/to/ca.pem
```

| 参数 | 类型 | 默认值 | 描述 |
|------|------|--------|------|
| `url` | string | 必需 | 连接字符串 |
| `max_connections` | int | 20 | 最大连接数 |
| `min_connections` | int | 5 | 最小连接数 |
| `connect_timeout` | int | 30 | 连接超时（秒） |
| `idle_timeout` | int | 600 | 空闲超时（秒） |

### redis

Redis 缓存配置。

```yaml
redis:
  # 连接字符串
  url: redis://host:6379

  # 连接池配置
  pool_size: 10

  # 超时配置
  connect_timeout: 5
  read_timeout: 5
  write_timeout: 5

  # 集群模式
  cluster:
    enabled: false
    nodes:
      - redis-1:6379
      - redis-2:6379
      - redis-3:6379

  # 哨兵模式
  sentinel:
    enabled: false
    master_name: mymaster
    nodes:
      - sentinel-1:26379
      - sentinel-2:26379
```

| 参数 | 类型 | 默认值 | 描述 |
|------|------|--------|------|
| `url` | string | 必需 | 连接字符串 |
| `pool_size` | int | 10 | 连接池大小 |
| `connect_timeout` | int | 5 | 连接超时（秒） |

### encryption

加密配置。

```yaml
encryption:
  # 主密钥（32 字节 hex）
  master_key: your-32-byte-master-key-in-hex

  # 或从 KMS 获取
  kms:
    enabled: false
    provider: aws  # aws | gcp | azure
    key_id: arn:aws:kms:region:account:key/key-id

  # DEK 策略
  dek_strategy: organization  # platform | organization | instance
```

| 参数 | 类型 | 默认值 | 描述 |
|------|------|--------|------|
| `master_key` | string | 必需 | 32 字节主密钥 |
| `dek_strategy` | string | organization | DEK 派生策略 |

### sidecar

Sidecar 解密服务配置。

```yaml
sidecar:
  # 是否启用
  enabled: false

  # 通信方式
  socket: /var/run/sidecar/sidecar.sock
  # 或 gRPC
  grpc:
    address: localhost:50051
    tls:
      enabled: false

  # 超时配置
  timeout_ms: 5000
```

### metrics

指标导出配置。

```yaml
metrics:
  # Prometheus
  enabled: true
  port: 9090
  path: /metrics

  # OTLP
  otlp:
    enabled: false
    endpoint: http://collector:4317
    protocol: grpc  # grpc | http
    interval_seconds: 15

  # 标签
  labels:
    environment: production
    region: us-east-1
```

| 参数 | 类型 | 默认值 | 描述 |
|------|------|--------|------|
| `enabled` | bool | true | 是否启用 |
| `port` | int | 9090 | Prometheus 端口 |
| `path` | string | /metrics | Prometheus 路径 |

### tracing

分布式追踪配置。

```yaml
tracing:
  # 是否启用
  enabled: false

  # 服务名
  service_name: orthic-gateway

  # OTLP 导出
  otlp:
    endpoint: http://collector:4317
    protocol: grpc

  # 采样策略
  sampling:
    strategy: probabilistic  # always | never | probabilistic | rate_limiting
    rate: 0.1

    # 总是采样的条件
    always_sample:
      - error: true
      - latency_gt_ms: 5000

  # 传播格式
  propagation:
    - w3c
    - b3
```

| 参数 | 类型 | 默认值 | 描述 |
|------|------|--------|------|
| `enabled` | bool | false | 是否启用 |
| `service_name` | string | orthic-gateway | 服务名 |
| `sampling.rate` | float | 0.1 | 采样率 |

### logging

日志配置。

```yaml
logging:
  # 日志级别
  level: info  # trace | debug | info | warn | error

  # 输出格式
  format: json  # json | text

  # 是否包含 Trace ID
  include_trace_id: true

  # 审计日志级别
  audit:
    level: full  # none | minimal | full
    include_content: true
    max_content_length: 10000
    redact_pii: true

  # 保留策略
  retention_days: 30
```

| 参数 | 类型 | 默认值 | 描述 |
|------|------|--------|------|
| `level` | string | info | 日志级别 |
| `format` | string | json | 输出格式 |
| `audit.level` | string | full | 审计日志级别 |

### quota

默认配额配置。

```yaml
quota:
  # 默认限制
  defaults:
    rpm: 100
    tpm: 100000
    rpd: 10000
    tpd: 10000000
    max_tokens: 4096

  # 算法
  algorithm: fixed_window  # fixed_window | sliding_window

  # 超限行为
  on_limit: reject  # reject | queue | degrade

  # 队列配置
  queue:
    max_size: 100
    timeout_seconds: 30
```

### guardrails

内容防护默认配置。

```yaml
guardrails:
  # 输入检测
  input:
    pii_detection: false
    pii_action: redact

    injection_detection: false
    injection_action: block

    sensitive_words:
      enabled: false
      action: block
      words: []

  # 输出检测
  output:
    pii_detection: false
    pii_action: redact

    liability_detection: false
    liability_action: warn

  # 外部服务
  webhook:
    enabled: false
    url: https://your-moderation-service/check
    timeout_ms: 1000
```

### cache

缓存配置。

```yaml
cache:
  # L1 本地缓存
  l1:
    max_capacity: 10000
    ttl_seconds: 300

  # L2 Redis 缓存
  l2:
    enabled: true
    ttl_seconds: 3600

  # 响应缓存
  response:
    enabled: false
    ttl_seconds: 3600
    match_fields:
      - model
      - messages
```

### providers

Provider 默认配置。

```yaml
providers:
  # 默认超时
  default_timeout_ms: 30000

  # 重试配置
  retry:
    max_attempts: 3
    initial_delay_ms: 1000
    max_delay_ms: 10000
    backoff_multiplier: 2

  # 健康检查
  health_check:
    enabled: true
    interval_seconds: 30
    timeout_seconds: 5
    unhealthy_threshold: 3

  # 熔断器
  circuit_breaker:
    enabled: true
    error_threshold: 0.5
    open_duration_seconds: 60
```

## 完整配置示例

```yaml
server:
  port: 8080
  host: 0.0.0.0
  workers: 4
  request_timeout: 300

database:
  url: ${DATABASE_URL}
  max_connections: 20
  min_connections: 5

redis:
  url: ${REDIS_URL}
  pool_size: 10

encryption:
  master_key: ${MASTER_KEY}
  dek_strategy: organization

metrics:
  enabled: true
  port: 9090
  otlp:
    enabled: true
    endpoint: http://otel-collector:4317

tracing:
  enabled: true
  service_name: orthic-gateway
  otlp:
    endpoint: http://otel-collector:4317
  sampling:
    strategy: probabilistic
    rate: 0.1

logging:
  level: info
  format: json
  audit:
    level: full
    include_content: true
    redact_pii: true

quota:
  defaults:
    rpm: 100
    tpm: 100000
  algorithm: fixed_window

guardrails:
  input:
    pii_detection: true
    pii_action: redact
    injection_detection: true
    injection_action: block

cache:
  l1:
    max_capacity: 10000
    ttl_seconds: 300
  l2:
    enabled: true

providers:
  retry:
    max_attempts: 3
  health_check:
    enabled: true
```

## 环境特定配置

### 开发环境

```yaml
server:
  port: 8080

logging:
  level: debug
  format: text

tracing:
  enabled: false

guardrails:
  input:
    pii_detection: false

quota:
  defaults:
    rpm: 1000  # 开发环境放宽限制
```

### 生产环境

```yaml
server:
  port: 8080
  workers: 8

database:
  max_connections: 50

logging:
  level: info
  format: json

tracing:
  enabled: true
  sampling:
    rate: 0.01  # 生产降低采样率

guardrails:
  input:
    pii_detection: true
    injection_detection: true

cache:
  l1:
    max_capacity: 50000
```

## 下一步

- [Docker 部署](./docker.md) - Docker 配置
- [Kubernetes 部署](./kubernetes.md) - K8s 配置
- [监控配置](../features/observability/metrics.md) - 监控设置
