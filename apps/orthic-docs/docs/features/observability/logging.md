# 审计日志

> **记录每一次 LLM 调用，让问题无处遁形**

审计日志是你了解 AI 应用使用情况的第一手资料。无论是排查问题、分析用量，还是满足合规要求，Orthic 都能为你提供完整、可靠的日志记录。

:::tip 核心能力
- **40+ 字段** — 记录每个请求的完整上下文
- **15+ 过滤器** — 多维度精准筛选
- **实时查看** — 毫秒级日志更新
- **自定义元数据** — 关联你的业务数据
- **导出分析** — CSV/JSON 格式导出
:::

---

## 日志能帮你做什么？

| 场景 | 日志能告诉你 |
|------|-------------|
| **排查问题** | 请求的完整上下文、错误原因、响应内容 |
| **用量分析** | 谁在用、用了多少、花了多少钱 |
| **合规审计** | 符合 GDPR、SOC2 的完整记录 |
| **异常检测** | 识别异常模式、潜在滥用 |

---

## 日志内容

每条日志记录以下信息：

### 基础信息

| 字段 | 说明 | 示例 |
|------|------|------|
| `log_id` | 唯一标识 | `log_abc123xyz` |
| `timestamp` | 请求时间 | `2024-01-15T10:30:00Z` |
| `api_key_id` | 使用的 Key | `key_xxx` |
| `route_id` | 路由 ID | `route_prod_chat` |

### 模型信息

| 字段 | 说明 | 示例 |
|------|------|------|
| `provider` | Provider 名称 | `openai` |
| `model` | 模型名称 | `gpt-4o` |
| `stream` | 是否流式 | `true` / `false` |

### 使用量

| 字段 | 说明 | 示例 |
|------|------|------|
| `input_tokens` | 输入 Token 数 | `150` |
| `output_tokens` | 输出 Token 数 | `200` |
| `cost_cents` | 成本（美分） | `1.5` |

### 性能

| 字段 | 说明 | 示例 |
|------|------|------|
| `latency_ms` | 总延迟 | `1200` |
| `ttft_ms` | 首 Token 时间 | `350` |

### 状态

| 字段 | 说明 | 示例 |
|------|------|------|
| `status` | 成功/失败 | `success` / `error` |
| `error_code` | 错误码（如有） | `rate_limited` |

### 自定义元数据

| 字段 | 说明 | 示例 |
|------|------|------|
| `metadata` | 你附加的业务标签 | `{"env": "prod", "_user": "user_123"}` |

---

## 自定义元数据

这是 Orthic 最强大的功能之一：**给每个请求打上你的业务标签**。

### 使用方式

通过 HTTP Header 传递元数据：

```bash
curl http://your-gateway/v1/chat/completions \
  -H "Authorization: Bearer sk-orth-xxx" \
  -H "X-Orthic-Meta-env: production" \
  -H "X-Orthic-Meta-feature: customer-support" \
  -H "X-Orthic-Meta-session-id: sess_abc123" \
  -H "X-Orthic-User: user_12345" \
  -d '{...}'
```

### 结果

请求完成后，日志中的 `metadata` 字段会包含：

```json
{
  "env": "production",
  "feature": "customer-support",
  "session-id": "sess_abc123",
  "_user": "user_12345"
}
```

### 特殊字段 `_user`

`X-Orthic-User` header 会被存储为 `_user` 字段，专门用于用户归因分析：

```bash
# 这个 header
-H "X-Orthic-User: user_12345"

# 变成这个字段
"_user": "user_12345"
```

### 常见用法

| 用途 | Header | 分析场景 |
|------|--------|----------|
| 区分环境 | `X-Orthic-Meta-env: prod` | 对比生产/测试用量 |
| 追踪功能 | `X-Orthic-Meta-feature: chat` | 各功能模块成本分析 |
| 关联业务 | `X-Orthic-Meta-order-id: xxx` | 追溯特定业务请求 |
| 会话追踪 | `X-Orthic-Meta-session-id: xxx` | 还原用户对话 |
| A/B 测试 | `X-Orthic-Meta-experiment: v2` | 对比实验组效果 |
| 用户归因 | `X-Orthic-User: user_123` | 分析用户级用量 |

### 限制

为防止滥用，元数据有以下限制：

| 限制 | 值 | 说明 |
|------|-----|------|
| 最大 Key 数 | 16 | 每个请求最多 16 个 Key |
| Key 最大长度 | 64 字符 | Key 名要简洁 |
| Value 最大长度 | 256 字符 | Value 会被截断 |
| Key 允许字符 | `a-z`, `0-9`, `-`, `_` | 只能用这些字符 |

---

## 在 Dashboard 中查看

### 筛选日志

1. 登录 **Web Console**
2. 进入 **Logs** 页面
3. 使用筛选条件：

| 筛选器 | 说明 |
|--------|------|
| **时间范围** | 选择开始和结束时间 |
| **API Key** | 按 Key 筛选 |
| **Route** | 按 Route 筛选 |
| **Status** | success / error |
| **User** | 按 `_user` 字段筛选 |
| **Metadata** | 按自定义字段筛选 |

### 按元数据筛选

在 **Metadata** 筛选器中输入：

```
env=production
```

或组合多个条件：

```
env=production AND feature=chat
```

### 查看详情

点击单条日志查看完整信息：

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
  "stream": false,
  "metadata": {
    "env": "production",
    "feature": "customer-support",
    "_user": "user_12345"
  }
}
```

---

## 配置日志

### 日志级别

控制记录的详细程度：

```yaml
logging:
  level: full  # none | minimal | full
```

| 级别 | 记录内容 |
|------|----------|
| `none` | 不记录日志 |
| `minimal` | 仅元数据（不含请求/响应内容） |
| `full` | 完整内容（包括请求/响应） |

### 内容记录

```yaml
logging:
  include_content: true       # 记录请求/响应内容
  max_content_length: 10000   # 截断超长内容
```

### 隐私保护

自动脱敏敏感信息：

```yaml
logging:
  redact_pii: true            # 自动脱敏 PII
  redact_patterns:            # 自定义脱敏规则
    - pattern: "sk-[a-zA-Z0-9]+"
      replacement: "[API_KEY]"
```

### 保留策略

```yaml
logging:
  retention_days: 30                 # 保留 30 天
  cleanup_schedule: "0 2 * * *"     # 每天凌晨 2 点清理
```

---

## 存储后端

### PostgreSQL（默认）

最简单的选择，适合中小规模：

```yaml
logging:
  backend: postgresql
  # 使用与主数据库相同的连接
```

### ClickHouse（推荐大规模）

处理大量日志的最佳选择：

```yaml
logging:
  backend: clickhouse
  clickhouse:
    url: http://clickhouse:8123
    database: orthic
    table: chat_logs
```

优势：
- 列式存储，查询快
- 高压缩比，省空间
- 支持复杂聚合分析

### 文件存储

简单场景或备份：

```yaml
logging:
  backend: file
  file:
    path: /var/log/orthic/audit
    rotation: daily
    max_files: 30
```

---

## 导出日志

### 通过 Dashboard

1. 设置筛选条件
2. 点击 **导出** 按钮
3. 选择格式：
   - **CSV** — 用于 Excel 分析
   - **JSON Lines** — 用于程序处理

### 通过 API

```bash
# 导出最近 1 小时的日志
curl "http://console:8080/api/v1/logs/export?start=-1h&format=jsonl" \
  -H "Authorization: Bearer admin-token"
```

---

## 合规要求

### GDPR

```yaml
logging:
  gdpr:
    enabled: true
    anonymize_ip: true              # IP 匿名化
    deletion_on_request: true       # 支持用户删除请求
```

### SOC 2

```yaml
logging:
  soc2:
    integrity_hash: true            # 日志完整性哈希
    tamper_detection: true          # 篡改检测
```

### 日志加密

```yaml
logging:
  encryption:
    enabled: true
    key_source: kms
    kms_key_id: arn:aws:kms:xxx
```

---

## 告警配置

当出现异常时及时通知：

```yaml
logging:
  alerts:
    # 高错误率告警
    - name: high_error_rate
      condition: error_rate > 0.1
      window: 5m
      action: notify

    # 异常用量告警
    - name: unusual_usage
      condition: requests > 10x_average
      window: 1h
      action: notify

    # 敏感内容告警
    - name: sensitive_content
      condition: pii_detected
      action: block_and_notify
```

通知渠道：

```yaml
logging:
  notifications:
    - type: webhook
      url: https://hooks.slack.com/xxx
    - type: email
      recipients:
        - security@example.com
```

---

## 性能优化

### 异步写入

日志不会阻塞请求处理：

```yaml
logging:
  async:
    enabled: true
    buffer_size: 1000           # 缓冲区大小
    flush_interval_ms: 1000     # 刷新间隔
```

### 采样

高流量时可以采样记录：

```yaml
logging:
  sampling:
    enabled: true
    rate: 0.1                   # 记录 10% 的请求
    always_log:
      - status: error           # 错误请求全记录
      - latency_gt_ms: 5000     # 慢请求全记录
```

---

## 常见问题

### Q: 元数据字段名有什么要求？

A: Key 只能包含小写字母、数字、连字符和下划线。例如 `env`、`order-id`、`session_id` 都是有效的。

### Q: 超过限制会怎样？

A: 超过 16 个 Key 时，多余的会被忽略。Value 超长会被截断到 256 字符。Key 包含非法字符会被跳过。

### Q: 元数据能用来做什么分析？

A: 常见场景：
- 按环境统计成本 (`env=prod` vs `env=staging`)
- 按功能分析用量 (`feature=chat` vs `feature=search`)
- 追踪特定用户 (`_user=xxx`)
- 还原会话上下文 (`session-id=xxx`)

### Q: 日志会影响性能吗？

A: 不会。日志使用异步写入，有独立的缓冲区。在高负载测试中，日志开销 < 1ms。

---

## 下一步

- [分布式追踪](./tracing.md) — 追踪请求的完整路径
- [指标系统](./metrics.md) — 监控关键业务指标
- [预算控制](./budget.md) — 设置花费上限
