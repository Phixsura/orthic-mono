# Request Logs 设计文档

> Phase 1 / Milestone 1.1 / 请求日志查询与保留

## 概述

实现请求审计日志的查询 API 和 7 天保留策略。

## 当前状态

| 功能 | 状态 | 位置 |
|------|------|------|
| 日志写入 | ✅ | `airlock-gateway/src/audit/` |
| 日志格式 | ✅ | `AuditEvent` struct |
| 查询 API | ❌ | 无 |
| 保留策略 | ❌ | 无 |

### 现有实现分析

**AuditEvent 结构：**
```rust
pub struct AuditEvent {
    pub timestamp: SystemTime,
    pub event_type: EventType,  // Request, Response, AuthSuccess, etc.
    pub request_id: String,
    pub tenant_id: Option<String>,
    pub user_id: Option<String>,
    pub model: Option<String>,
    pub provider: Option<String>,
    pub latency_ms: Option<u64>,
    pub tokens_in: Option<u32>,
    pub tokens_out: Option<u32>,
    pub status_code: Option<u16>,
    pub error: Option<String>,
}
```

**写入方式：**
- `StdoutWriter`: 输出到 tracing
- `FileWriter`: 追加到文件 (JSON lines)
- `DatabaseWriter`: 写入 `audit_logs` 表

**问题：**
当前 `DatabaseWriter` 将事件写入通用 `audit_logs` 表，该表结构不适合高效的请求日志查询：
- 没有专门的 `model`, `tokens_in`, `tokens_out` 列
- 细节存储在 JSON `details` 字段，查询效率低
- 审计日志和请求日志混在一起

---

## 方案设计

### 方案选择

| 方案 | 优点 | 缺点 |
|------|------|------|
| A. 复用 audit_logs 表 | 改动小 | 查询效率低，字段不匹配 |
| **B. 新建 request_logs 表** | 查询高效，字段专用 | 需要新表和迁移 |

**选择方案 B** - 新建专用 `request_logs` 表。

---

## 数据库设计

### 表结构

```sql
CREATE TABLE request_logs (
    id              BIGSERIAL PRIMARY KEY,
    request_id      VARCHAR(64) NOT NULL,

    -- 身份信息
    api_key_id      VARCHAR(64),
    organization_id VARCHAR(64),
    team_id         VARCHAR(64),

    -- 请求信息
    model           VARCHAR(128),
    provider        VARCHAR(64),
    endpoint_id     VARCHAR(64),
    is_streaming    BOOLEAN DEFAULT FALSE,

    -- Token 统计
    tokens_in       INTEGER,
    tokens_out      INTEGER,
    tokens_total    INTEGER GENERATED ALWAYS AS (COALESCE(tokens_in, 0) + COALESCE(tokens_out, 0)) STORED,

    -- 成本信息
    cost_usd        DECIMAL(10, 6),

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

    -- 索引优化
    CONSTRAINT request_logs_request_id_key UNIQUE (request_id)
);

-- 查询索引
CREATE INDEX idx_request_logs_created_at ON request_logs (created_at DESC);
CREATE INDEX idx_request_logs_api_key_id ON request_logs (api_key_id, created_at DESC);
CREATE INDEX idx_request_logs_org_id ON request_logs (organization_id, created_at DESC);
CREATE INDEX idx_request_logs_model ON request_logs (model, created_at DESC);
CREATE INDEX idx_request_logs_status ON request_logs (status, created_at DESC);
CREATE INDEX idx_request_logs_risk_level ON request_logs (risk_level, created_at DESC) WHERE risk_level IS NOT NULL;

-- 分区表 (可选，高吞吐量场景)
-- CREATE TABLE request_logs (...) PARTITION BY RANGE (created_at);
```

### 字段说明

| 字段 | 类型 | 说明 |
|------|------|------|
| `request_id` | VARCHAR(64) | LogId，唯一标识 |
| `api_key_id` | VARCHAR(64) | 使用的 API Key ID |
| `organization_id` | VARCHAR(64) | 组织 ID |
| `model` | VARCHAR(128) | 请求的模型 |
| `provider` | VARCHAR(64) | 实际使用的 Provider |
| `tokens_in` | INTEGER | 输入 tokens |
| `tokens_out` | INTEGER | 输出 tokens |
| `tokens_total` | INTEGER | 自动计算总 tokens |
| `cost_usd` | DECIMAL | 成本（美元） |
| `latency_ms` | INTEGER | 总延迟（毫秒） |
| `ttft_ms` | INTEGER | 首 token 延迟（流式） |
| `status` | VARCHAR(32) | 状态：success/error/rate_limited/... |
| `risk_level` | VARCHAR(16) | 风险等级 |
| `risk_types` | TEXT[] | 检测到的风险类型数组 |

---

## API 设计

### 查询请求日志

```
GET /api/v1/logs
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
GET /api/v1/logs/{request_id}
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
GET /api/v1/logs/stats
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
      "model": "gpt-4o",
      "request_count": 5000,
      "success_count": 4950,
      "error_count": 50,
      "total_tokens": 1500000,
      "total_cost_usd": 7.50,
      "avg_latency_ms": 1234,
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

### 配置

```yaml
audit:
  request_logs:
    retention_days: 7           # 保留天数
    cleanup_schedule: "0 3 * * *"  # 每天凌晨 3 点清理
    cleanup_batch_size: 10000   # 每批删除数量
```

### 清理实现

```rust
pub struct RequestLogRetention {
    store: RequestLogStore,
    retention_days: u32,
    batch_size: i64,
}

impl RequestLogRetention {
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

        info_!(deleted = total_deleted, cutoff = %cutoff, "request logs cleanup completed");
        Ok(total_deleted)
    }
}
```

### 定时任务

使用 `tokio-cron-scheduler` 或简单的 interval：

```rust
// 启动时注册清理任务
tokio::spawn(async move {
    let mut interval = tokio::time::interval(Duration::from_secs(86400)); // 每天

    loop {
        interval.tick().await;

        if let Err(e) = retention.cleanup().await {
            error_!(error = %e, "request logs cleanup failed");
        }
    }
});
```

---

## 实现计划

### 模块结构

```
crates/
├── orthic-storage/src/
│   ├── request_log.rs    # 新增：RequestLogStore
│   └── mod.rs            # 导出
│
├── airlock-gateway/src/
│   ├── audit/
│   │   ├── mod.rs
│   │   ├── event.rs
│   │   ├── logger.rs
│   │   └── writer.rs
│   │       └── RequestLogWriter  # 新增
│   │
│   ├── api/
│   │   ├── handlers.rs
│   │   │   └── logs handlers     # 新增
│   │   └── types.rs
│   │       └── LogQuery, LogResponse  # 新增
│   │
│   └── retention/          # 新增
│       └── mod.rs          # 保留策略
```

### 任务拆分

| 任务 | 预估时间 | 依赖 |
|------|----------|------|
| 1. 创建 `request_logs` 表迁移 | 1h | - |
| 2. 实现 `RequestLogStore` | 2h | 1 |
| 3. 实现 `RequestLogWriter` | 1h | 2 |
| 4. 实现查询 API handlers | 2h | 2 |
| 5. 实现聚合统计 API | 2h | 2 |
| 6. 实现保留策略清理 | 1h | 2 |
| 7. 集成和测试 | 2h | 1-6 |

**总计：约 11 小时**

---

## 测试计划

### 单元测试

- `RequestLogStore::insert` - 插入日志
- `RequestLogStore::list` - 多条件查询
- `RequestLogStore::get` - 单条查询
- `RequestLogStore::stats` - 聚合统计
- `RequestLogStore::delete_before` - 过期删除

### 集成测试

- 完整请求流程 → 日志写入 → 查询验证
- 并发写入性能测试
- 保留策略清理测试

### API 测试

```bash
# 查询日志
curl "http://localhost:8080/api/v1/logs?start_time=2024-12-22T00:00:00Z&limit=10"

# 按模型过滤
curl "http://localhost:8080/api/v1/logs?model=gpt-4o&status=success"

# 单条查询
curl "http://localhost:8080/api/v1/logs/20241222120000192168001001abc"

# 统计
curl "http://localhost:8080/api/v1/logs/stats?group_by=model&start_time=2024-12-22T00:00:00Z"
```

---

## 性能考量

### 写入优化

- 使用批量插入 (每 100 条或每 100ms)
- 异步写入，不阻塞请求

### 查询优化

- 强制 `start_time`/`end_time` 范围（最大 7 天）
- 分页限制 (max 1000)
- 使用覆盖索引

### 存储优化

- 7 天保留，预估：
  - 10K RPS → 每天 864M 条 → 7 天 6B 条
  - 需要分区表或考虑 TimescaleDB

---

## 安全考量

- API Key 只能查询自己的日志
- 管理员可查询组织内所有日志
- 敏感字段（如请求内容）不存储在此表

---

*文档版本: 1.0*
*创建日期: 2024-12-22*
*状态: 设计中*
