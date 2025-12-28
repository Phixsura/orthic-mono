# Chat Logs 设计文档

> Phase 1 / Milestone 1.1 / 请求日志查询与保留

## 概述

实现 LLM Chat API 请求日志的查询 API 和 7 天保留策略。

---

## Chat Logs vs Audit Logs

系统中有两种日志，用途不同：

| 维度 | Chat Logs (聊天日志) | Audit Logs (审计日志) |
|------|------------------------|----------------------|
| **记录内容** | 每个 API 请求 (chat completions) | 管理操作 (配置变更) |
| **关注点** | 请求详情：tokens, 成本, 延迟, 风险 | 操作追踪：谁做了什么 |
| **数据量** | 高频，可能 10K+ RPS | 低频，每天几百条 |
| **保留期** | 7 天 (可配置) | 1-7 年 (合规要求) |
| **查询场景** | 使用分析、成本统计、故障排查 | 安全审计、合规检查 |
| **存储位置** | `chat_logs` 表 | `audit_logs` 表 (已有) |
| **实现位置** | `airlock-gateway/src/audit/` | `orthic-storage/src/audit.rs` |

### Chat Logs 示例

```json
{
  "request_id": "20241222120000192168001001abc",
  "api_key_id": "ak_xxx",
  "model": "gpt-4o",
  "tokens_in": 150,
  "tokens_out": 500,
  "cost_usd": 0.00325,
  "latency_ms": 1234,
  "status": "success"
}
```

**用途：**
- "过去 7 天用了多少 tokens？"
- "gpt-4o 的平均延迟是多少？"
- "哪些请求触发了风险检测？"
- "这个 request_id 的详细信息？"

### Audit Logs 示例

```json
{
  "actor_id": "user_123",
  "actor_type": "user",
  "action": "api_key.create",
  "resource_type": "api_key",
  "resource_id": "ak_xxx",
  "details": {"name": "Production Key"},
  "status": "success"
}
```

**用途：**
- "谁创建了这个 API Key？"
- "Provider 配置何时被修改？"
- "过去一个月有哪些敏感操作？"
- "合规审计报告"

### 架构图

```
┌─────────────────────────────────────────────────────────────────┐
│                        AIRLOCK GATEWAY                          │
├─────────────────────────────────────────────────────────────────┤
│                                                                  │
│   ┌─────────────────┐         ┌─────────────────┐               │
│   │  Chat Request   │         │  Management API │               │
│   │  /v1/chat/...   │         │  /api/v1/...    │               │
│   └────────┬────────┘         └────────┬────────┘               │
│            │                           │                         │
│            ▼                           ▼                         │
│   ┌─────────────────┐         ┌─────────────────┐               │
│   │   Chat Logs     │         │   Audit Logs    │               │
│   │  (每个请求)      │         │  (管理操作)      │               │
│   └────────┬────────┘         └────────┬────────┘               │
│            │                           │                         │
└────────────┼───────────────────────────┼─────────────────────────┘
             │                           │
             ▼                           ▼
    ┌─────────────────┐         ┌─────────────────┐
    │    chat_logs    │         │   audit_logs    │
    │  (高频, 7天)     │         │  (低频, 长期)    │
    └─────────────────┘         └─────────────────┘
```

---

## 当前状态

| 功能 | 状态 | 位置 |
|------|------|------|
| 日志写入 | ✅ | `airlock-gateway/src/audit/writer.rs` |
| 日志格式 | ✅ | `AuditEvent` struct |
| 查询 API | ✅ | `/api/v1/chat-logs` |
| 聚合统计 | ✅ | `/api/v1/chat-logs/stats` |
| 保留策略 | ✅ | `ChatLogRetention` |

---

## 数据库设计

### 表结构

```sql
CREATE TABLE chat_logs (
    id              BIGSERIAL PRIMARY KEY,
    request_id      VARCHAR(64) NOT NULL,

    -- 身份信息
    api_key_id      VARCHAR(32),
    organization_id VARCHAR(32),
    team_id         VARCHAR(32),

    -- 请求信息
    model           VARCHAR(128),
    provider        VARCHAR(64),
    endpoint_id     VARCHAR(32),
    is_streaming    BOOLEAN DEFAULT FALSE,

    -- Token 统计
    tokens_in       INTEGER,
    tokens_out      INTEGER,
    tokens_total    INTEGER GENERATED ALWAYS AS (COALESCE(tokens_in, 0) + COALESCE(tokens_out, 0)) STORED,

    -- 成本信息 (microcents: 1/1000000 USD)
    cost_microcents BIGINT,

    -- 性能信息
    latency_ms      INTEGER,
    ttft_ms         INTEGER,  -- Time to first token (streaming)

    -- 状态
    status          VARCHAR(32) NOT NULL,  -- success, error, rate_limited, quota_exceeded, blocked
    status_code     SMALLINT,
    error_message   TEXT,

    -- 风险信息
    risk_level      VARCHAR(16),  -- none, low, medium, high, critical
    risk_types      TEXT[],       -- pii_detected, injection_detected, etc.

    -- 时间戳
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    CONSTRAINT chat_logs_request_id_key UNIQUE (request_id)
);

-- 查询索引
CREATE INDEX idx_chat_logs_created_at ON chat_logs (created_at DESC);
CREATE INDEX idx_chat_logs_api_key_id ON chat_logs (api_key_id, created_at DESC) WHERE api_key_id IS NOT NULL;
CREATE INDEX idx_chat_logs_org_id ON chat_logs (organization_id, created_at DESC) WHERE organization_id IS NOT NULL;
CREATE INDEX idx_chat_logs_model ON chat_logs (model, created_at DESC) WHERE model IS NOT NULL;
CREATE INDEX idx_chat_logs_status ON chat_logs (status, created_at DESC);
CREATE INDEX idx_chat_logs_risk_level ON chat_logs (risk_level, created_at DESC) WHERE risk_level IS NOT NULL;
```

### 字段说明

| 字段 | 类型 | 说明 |
|------|------|------|
| `request_id` | VARCHAR(64) | LogId，唯一标识 |
| `api_key_id` | VARCHAR(32) | 使用的 API Key ID |
| `organization_id` | VARCHAR(32) | 组织 ID |
| `model` | VARCHAR(128) | 请求的模型 |
| `provider` | VARCHAR(64) | 实际使用的 Provider |
| `tokens_in` | INTEGER | 输入 tokens |
| `tokens_out` | INTEGER | 输出 tokens |
| `tokens_total` | INTEGER | 自动计算总 tokens |
| `cost_microcents` | BIGINT | 成本（微分，1/1000000 USD） |
| `latency_ms` | INTEGER | 总延迟（毫秒） |
| `ttft_ms` | INTEGER | 首 token 延迟（流式） |
| `status` | VARCHAR(32) | 状态：success/error/rate_limited/... |
| `risk_level` | VARCHAR(16) | 风险等级 |
| `risk_types` | TEXT[] | 检测到的风险类型数组 |

---

## API 设计

### 查询请求日志

```
GET /api/v1/chat-logs
```

**Query Parameters:**

| 参数 | 类型 | 说明 | 示例 |
|------|------|------|------|
| `start_time` | ISO8601 | 开始时间 | `2024-01-01T00:00:00Z` |
| `end_time` | ISO8601 | 结束时间 | `2024-01-02T00:00:00Z` |
| `api_key_id` | string | API Key ID | `ak_xxx` |
| `organization_id` | string | 组织 ID | `org_xxx` |
| `model` | string | 模型名称 | `gpt-4o` |
| `provider` | string | Provider | `openai` |
| `status` | string | 状态 | `success`, `error` |
| `risk_level` | string | 风险等级 | `high`, `critical` |
| `min_tokens` | integer | 最小 tokens | `1000` |
| `max_tokens` | integer | 最大 tokens | `10000` |
| `limit` | integer | 返回数量 (max 1000) | `100` |
| `offset` | integer | 偏移量 | `0` |
| `order` | string | 排序 | `desc` (default), `asc` |

**Response:**

```json
{
  "data": [
    {
      "request_id": "20241222120000192168001001abc",
      "api_key_id": "ak_xxx",
      "organization_id": "org_xxx",
      "model": "gpt-4o",
      "provider": "openai",
      "is_streaming": true,
      "tokens_in": 150,
      "tokens_out": 500,
      "tokens_total": 650,
      "cost_usd": 0.00325,
      "latency_ms": 1234,
      "ttft_ms": 89,
      "status": "success",
      "status_code": 200,
      "risk_level": null,
      "risk_types": [],
      "created_at": "2024-12-22T12:00:00.123Z"
    }
  ],
  "pagination": {
    "total": 1234,
    "limit": 100,
    "offset": 0,
    "has_more": true
  }
}
```

### 获取单条日志

```
GET /api/v1/chat-logs/{request_id}
```

**Response:**

```json
{
  "request_id": "20241222120000192168001001abc",
  "api_key_id": "ak_xxx",
  "organization_id": "org_xxx",
  "team_id": "team_xxx",
  "model": "gpt-4o",
  "provider": "openai",
  "endpoint_id": "ep_xxx",
  "is_streaming": true,
  "tokens_in": 150,
  "tokens_out": 500,
  "tokens_total": 650,
  "cost_usd": 0.00325,
  "latency_ms": 1234,
  "ttft_ms": 89,
  "status": "success",
  "status_code": 200,
  "error_message": null,
  "risk_level": null,
  "risk_types": [],
  "created_at": "2024-12-22T12:00:00.123Z"
}
```

### 聚合统计

```
GET /api/v1/chat-logs/stats
```

**Query Parameters:**

| 参数 | 类型 | 说明 |
|------|------|------|
| `start_time` | ISO8601 | 开始时间 |
| `end_time` | ISO8601 | 结束时间 |
| `group_by` | string | 分组：`model`, `provider`, `status`, `hour`, `day` |
| `organization_id` | string | 可选过滤 |

**Response (group_by=model):**

```json
{
  "data": [
    {
      "group_value": "gpt-4o",
      "request_count": 5000,
      "success_count": 4950,
      "error_count": 50,
      "total_tokens_in": 750000,
      "total_tokens_out": 750000,
      "total_cost_usd": 7.50,
      "avg_latency_ms": 1234.5,
      "p95_latency_ms": 2500
    }
  ],
  "period": {
    "start": "2024-12-22T00:00:00Z",
    "end": "2024-12-22T23:59:59Z"
  }
}
```

---

## 保留策略

### 实现

```rust
pub struct ChatLogRetention {
    store: ChatLogStore,
    retention_days: u32,
    batch_size: i64,
}

impl ChatLogRetention {
    /// 清理过期日志
    pub async fn cleanup(&self) -> Result<u64, StorageError> {
        let cutoff = Utc::now() - Duration::days(self.retention_days as i64);
        let mut total_deleted = 0u64;

        loop {
            let deleted = self.store
                .delete_before(cutoff, self.batch_size)
                .await?;

            total_deleted += deleted;

            if deleted < self.batch_size as u64 {
                break;
            }

            // 避免长时间锁表
            tokio::time::sleep(Duration::from_millis(100)).await;
        }

        info_!(deleted = total_deleted, cutoff = %cutoff, "chat logs cleanup completed");
        Ok(total_deleted)
    }
}
```

### 后台任务

在 `main.rs` 中启动：

```rust
// Start chat log retention cleanup (runs daily)
let chat_log_store = ChatLogStore::new(pool.clone());
let retention = ChatLogRetention::with_defaults(chat_log_store);
let _retention_handle = retention.spawn(std::time::Duration::from_secs(86400)); // 24 hours
info_!(retention_days = 7, "chat log retention task started");
```

---

## 模块结构

```
crates/
├── orthic-storage/src/
│   ├── chat_log.rs      # ChatLogStore, ChatLogQuery, ChatLogStats
│   ├── models.rs        # ChatLog, ChatLogChangeset
│   └── lib.rs           # exports
│
├── airlock-gateway/src/
│   ├── audit/
│   │   └── writer.rs    # DatabaseWriter (writes to chat_logs)
│   │
│   ├── api/
│   │   ├── handlers.rs  # list_chat_logs, get_chat_log, get_chat_logs_stats
│   │   └── types.rs     # ChatLogResponse, ChatLogsStatsResponse
│   │
│   └── retention.rs     # ChatLogRetention
```

---

## API 测试

```bash
# 查询日志
curl -H "X-Owner-Id: user_123" \
  "http://localhost:8080/api/v1/chat-logs?start_time=2024-12-22T00:00:00Z&limit=10"

# 按模型过滤
curl -H "X-Owner-Id: user_123" \
  "http://localhost:8080/api/v1/chat-logs?model=gpt-4o&status=success"

# 单条查询
curl -H "X-Owner-Id: user_123" \
  "http://localhost:8080/api/v1/chat-logs/20241222120000192168001001abc"

# 统计
curl -H "X-Owner-Id: user_123" \
  "http://localhost:8080/api/v1/chat-logs/stats?group_by=model&start_time=2024-12-22T00:00:00Z"
```

---

## 性能考量

### 写入优化

- 异步写入，不阻塞请求
- 使用 unbounded channel 缓冲

### 查询优化

- 强制 `start_time`/`end_time` 范围
- 分页限制 (max 1000)
- 使用覆盖索引

### 存储优化

- 7 天保留自动清理
- 高吞吐场景可考虑表分区

---

## 安全考量

- API Key 只能查询自己的日志
- 管理员可查询组织内所有日志
- 敏感字段（如请求内容）不存储在此表

---

*文档版本: 2.0*
*更新日期: 2024-12-22*
*状态: 已实现*
