# Virtual Key + 隔离解密 设计文档

## 一、背景与目标

### 1.1 现状

当前 Orthic 的 Provider API Key 管理：
- Provider API Key 直接存储在 `providers` 表（AES-256-GCM 加密）
- 解密在 Gateway 主进程中进行
- 一个 Route 绑定一个 Provider

### 1.2 目标

参考 Portkey 的 Virtual Key 方案，实现：

| 功能 | 描述 |
|------|------|
| **Virtual Key 抽象** | Provider API Key 的安全抽象层，支持多 Key 管理 |
| **Per-Key 限额** | 每个 Virtual Key 独立的成本/速率限制 |
| **Key 轮换** | 支持多 Key 轮换、负载均衡、故障转移 |
| **隔离解密** | 解密在独立 Sidecar 进程中进行，主进程不接触明文 |

### 1.3 安全等级

```
Level 1: 加密存储 (当前已实现)
         └── AES-256-GCM + Per-Org DEK

Level 2: 访问隔离 (本次实现)
         └── Virtual Key 抽象 + 隔离解密

Level 3: 硬件隔离 (未来可选)
         └── AWS Nitro Enclaves / SGX
```

---

## 二、架构设计

### 2.1 整体架构

```
                                    ┌─────────────────────────┐
                                    │   orthic-console        │
                                    │   (管理 Virtual Keys)   │
                                    └───────────┬─────────────┘
                                                │ CRUD
                                                ▼
┌─────────────┐    ┌─────────────────────────────────────────────────────┐
│   Client    │    │                    PostgreSQL                        │
│  (SDK/API)  │    │  ┌─────────────┐  ┌───────────────┐  ┌───────────┐  │
└──────┬──────┘    │  │  api_keys   │  │ virtual_keys  │  │ providers │  │
       │           │  └─────────────┘  └───────────────┘  └───────────┘  │
       │           └─────────────────────────────────────────────────────┘
       │ API Key                              │
       ▼                                      │ encrypted_key
┌──────────────────────────────────┐          │
│        Airlock Gateway           │          │
│  ┌────────────────────────────┐  │          │
│  │  1. Auth (验证 API Key)    │  │          │
│  │  2. Route (查找路由)       │  │          │
│  │  3. Select Virtual Key     │  │◄─────────┘
│  │     (轮换/负载均衡)        │  │
│  │  4. Check Limits           │  │
│  │     (Per-Key 限额)         │  │
│  │  5. Forward to Sidecar ────┼──┼──────────┐
│  └────────────────────────────┘  │          │
└──────────────────────────────────┘          │
                                              │ gRPC (encrypted_key + request)
                                              ▼
                              ┌───────────────────────────────┐
                              │     Decryption Sidecar        │
                              │  ┌─────────────────────────┐  │
                              │  │  1. Decrypt Key         │  │
                              │  │  2. Build HTTP Request  │  │
                              │  │  3. Forward to LLM      │  │
                              │  │  4. Return Response     │  │
                              │  │  5. Destroy Plaintext   │  │
                              │  └─────────────────────────┘  │
                              └───────────────┬───────────────┘
                                              │
                                              ▼
                                    ┌─────────────────┐
                                    │  LLM Provider   │
                                    │ (OpenAI/Claude) │
                                    └─────────────────┘
```

### 2.2 组件职责

| 组件 | 职责 | 接触明文 Key |
|------|------|-------------|
| **Console** | Virtual Key CRUD、限额配置 | ❌ 只处理加密后的 |
| **Gateway** | 认证、路由、限额检查、Key 选择 | ❌ 只传递 encrypted_key |
| **Sidecar** | 解密、构建请求、转发 | ✅ 仅在请求期间 |
| **PostgreSQL** | 存储 encrypted_key | ❌ 只存加密数据 |

---

## 三、数据模型设计

### 3.1 新增表：virtual_keys

```sql
CREATE TABLE virtual_keys (
    -- 主键
    id              VARCHAR(32) PRIMARY KEY,  -- vk_xxxx

    -- 归属
    provider_id     VARCHAR(32) NOT NULL REFERENCES providers(id),
    workspace_id    VARCHAR(32) NOT NULL,
    organization_id VARCHAR(32) NOT NULL,

    -- 基本信息
    name            VARCHAR(255) NOT NULL,    -- 显示名称，如 "OpenAI Production Key 1"
    description     TEXT,

    -- 加密的 Provider API Key
    encrypted_key   TEXT NOT NULL,            -- AES-256-GCM 加密后的 ciphertext (hex)
    key_nonce       VARCHAR(32) NOT NULL,     -- nonce (base64)
    key_prefix      VARCHAR(8),               -- 密钥前缀，用于识别 (如 "sk-proj")

    -- 状态
    enabled         BOOLEAN DEFAULT true,

    -- 轮换配置
    weight          INTEGER DEFAULT 100,      -- 权重 (用于 weighted 策略)
    priority        INTEGER DEFAULT 0,        -- 优先级 (用于 fallback 策略)

    -- Per-Key 限额
    rate_limit_rpm  INTEGER,                  -- 独立 RPM 限制 (null = 无限制)
    rate_limit_tpm  INTEGER,                  -- 独立 TPM 限制
    max_cost_usd    DECIMAL(10,4),            -- 成本上限 (USD)
    current_cost_usd DECIMAL(10,4) DEFAULT 0, -- 当前已用成本
    cost_reset_at   TIMESTAMPTZ,              -- 成本重置时间

    -- 健康状态 (用于自动故障转移)
    health_status   VARCHAR(20) DEFAULT 'healthy',  -- healthy/degraded/unhealthy
    last_used_at    TIMESTAMPTZ,
    last_error      TEXT,
    error_count     INTEGER DEFAULT 0,

    -- 审计
    created_by      VARCHAR(32),
    created_at      TIMESTAMPTZ DEFAULT NOW(),
    updated_at      TIMESTAMPTZ DEFAULT NOW(),
    rotated_at      TIMESTAMPTZ,              -- 上次轮换时间

    -- 索引
    UNIQUE(workspace_id, name)
);

CREATE INDEX idx_virtual_keys_provider ON virtual_keys(provider_id);
CREATE INDEX idx_virtual_keys_workspace ON virtual_keys(workspace_id);
CREATE INDEX idx_virtual_keys_enabled ON virtual_keys(enabled) WHERE enabled = true;
```

### 3.2 修改表：route_configs

```sql
-- 新增字段
ALTER TABLE route_configs ADD COLUMN virtual_key_ids VARCHAR(32)[] DEFAULT '{}';
ALTER TABLE route_configs ADD COLUMN key_selection_mode VARCHAR(20) DEFAULT 'round_robin';

-- key_selection_mode 取值：
-- - round_robin: 轮询
-- - random: 随机
-- - weighted: 按权重
-- - fallback: 按优先级故障转移
-- - least_cost: 选择当前成本最低的
```

### 3.3 新增表：virtual_key_usage (用于 Per-Key 限额追踪)

```sql
CREATE TABLE virtual_key_usage (
    id              BIGSERIAL PRIMARY KEY,
    virtual_key_id  VARCHAR(32) NOT NULL REFERENCES virtual_keys(id),

    -- 时间窗口
    window_start    TIMESTAMPTZ NOT NULL,     -- 窗口开始时间
    window_type     VARCHAR(10) NOT NULL,     -- 'minute' | 'hour' | 'day' | 'month'

    -- 使用量
    request_count   INTEGER DEFAULT 0,
    token_count     INTEGER DEFAULT 0,
    cost_usd        DECIMAL(10,6) DEFAULT 0,
    error_count     INTEGER DEFAULT 0,

    -- 唯一约束
    UNIQUE(virtual_key_id, window_start, window_type)
);

CREATE INDEX idx_vk_usage_key_window ON virtual_key_usage(virtual_key_id, window_start);
```

### 3.4 数据关系

```
┌─────────────┐       ┌─────────────────┐       ┌─────────────┐
│  api_keys   │       │  route_configs  │       │  providers  │
│  (用户凭证) │       │    (路由配置)   │       │ (Provider)  │
├─────────────┤       ├─────────────────┤       ├─────────────┤
│ id          │       │ route_id        │       │ id          │
│ workspace_id│       │ virtual_key_ids │──┐    │ name        │
└─────────────┘       │ key_selection   │  │    │ base_url    │
      │               └─────────────────┘  │    └─────────────┘
      │                                    │           ▲
      │ Route                              │           │
      ▼                                    ▼           │
┌─────────────┐                   ┌─────────────────┐  │
│   routes    │                   │  virtual_keys   │──┘
├─────────────┤                   ├─────────────────┤
│ id          │                   │ id              │
│ workspace_id│                   │ provider_id     │
│ path_pattern│                   │ encrypted_key   │
└─────────────┘                   │ weight/priority │
                                  │ rate_limit_rpm  │
                                  │ max_cost_usd    │
                                  └─────────────────┘
```

---

## 四、Virtual Key 选择策略

### 4.1 策略类型

```rust
pub enum KeySelectionMode {
    /// 轮询：依次选择每个 Key
    RoundRobin,

    /// 随机：随机选择一个 Key
    Random,

    /// 加权：按 weight 字段加权选择
    Weighted,

    /// 故障转移：按 priority 顺序，失败时切换下一个
    Fallback,

    /// 最低成本：选择 current_cost_usd 最低的
    LeastCost,
}
```

### 4.2 选择流程

```
输入: virtual_key_ids = [vk_001, vk_002, vk_003]
      selection_mode = weighted

                    ┌─────────────────────────────┐
                    │    Virtual Key Selector     │
                    └─────────────────────────────┘
                                  │
                    ┌─────────────┴─────────────┐
                    ▼                           ▼
            ┌───────────────┐           ┌───────────────┐
            │ 过滤不可用 Key │           │  健康检查     │
            │ • enabled=false│          │ • error_count │
            │ • 超过限额     │           │ • health_status│
            └───────────────┘           └───────────────┘
                    │                           │
                    └─────────────┬─────────────┘
                                  ▼
                    ┌─────────────────────────────┐
                    │    按策略选择               │
                    │                             │
                    │  weighted:                  │
                    │  vk_001 (weight=50)  ──► 50%│
                    │  vk_002 (weight=30)  ──► 30%│
                    │  vk_003 (weight=20)  ──► 20%│
                    └─────────────────────────────┘
                                  │
                                  ▼
                         Selected: vk_002
```

### 4.3 健康检查与自动降级

```rust
/// 健康状态判断
fn evaluate_health(vk: &VirtualKey) -> HealthStatus {
    // 连续错误超过阈值 → unhealthy
    if vk.error_count >= 5 {
        return HealthStatus::Unhealthy;
    }

    // 最近有错误但未超阈值 → degraded
    if vk.error_count > 0 && vk.last_error_at.elapsed() < Duration::from_secs(60) {
        return HealthStatus::Degraded;
    }

    HealthStatus::Healthy
}

/// 请求后更新状态
fn update_after_request(vk: &mut VirtualKey, success: bool) {
    if success {
        vk.error_count = 0;
        vk.health_status = HealthStatus::Healthy;
    } else {
        vk.error_count += 1;
        vk.health_status = evaluate_health(vk);
    }
    vk.last_used_at = Some(Utc::now());
}
```

---

## 五、Per-Key 限额设计

### 5.1 限额类型

| 限额类型 | 字段 | 窗口 | 说明 |
|---------|------|------|------|
| **RPM** | `rate_limit_rpm` | 分钟 | 每分钟请求数 |
| **TPM** | `rate_limit_tpm` | 分钟 | 每分钟 Token 数 |
| **成本** | `max_cost_usd` | 月/自定义 | 累计成本上限 |

### 5.2 检查流程

```
请求到达
    │
    ▼
┌─────────────────────────────────┐
│  1. 检查 API Key Quota          │  ← 已有逻辑
│     (workspace 级别)            │
└─────────────────────────────────┘
    │ Pass
    ▼
┌─────────────────────────────────┐
│  2. 选择 Virtual Key            │
└─────────────────────────────────┘
    │
    ▼
┌─────────────────────────────────┐
│  3. 检查 Virtual Key Quota      │  ← 新增
│     • rate_limit_rpm            │
│     • rate_limit_tpm            │
│     • max_cost_usd              │
└─────────────────────────────────┘
    │ Pass                │ Fail
    ▼                     ▼
  继续请求            ┌─────────────────┐
                      │ 尝试下一个 Key  │
                      │ (如果有配置多个) │
                      └─────────────────┘
                            │ 全部失败
                            ▼
                      返回 429 限额超出
```

### 5.3 成本计算

```rust
/// 请求完成后更新成本
async fn update_usage(
    vk_id: &str,
    tokens: TokenUsage,
    model: &str,
) -> Result<()> {
    // 获取模型定价
    let pricing = get_model_pricing(model)?;

    // 计算成本
    let cost = (tokens.prompt * pricing.input_per_1k / 1000.0)
             + (tokens.completion * pricing.output_per_1k / 1000.0);

    // 更新累计成本
    sqlx::query!(
        r#"
        UPDATE virtual_keys
        SET current_cost_usd = current_cost_usd + $1,
            last_used_at = NOW()
        WHERE id = $2
        "#,
        cost,
        vk_id
    ).execute(&pool).await?;

    // 记录到 usage 表
    record_usage(vk_id, tokens, cost).await?;

    Ok(())
}
```

---

## 六、Decryption Sidecar 设计

### 6.1 为什么需要 Sidecar

| 问题 | Sidecar 解决方案 |
|------|-----------------|
| Gateway 被攻破可能泄露明文 Key | Sidecar 独立进程，攻击面隔离 |
| 明文 Key 在内存中时间过长 | Sidecar 解密后立即使用并销毁 |
| 需要更高安全等级（金融/医疗） | 可部署在安全飞地 (Enclave) |

### 6.2 通信协议

使用 gRPC 进行 Gateway ↔ Sidecar 通信：

```protobuf
syntax = "proto3";

package orthic.sidecar;

service DecryptionService {
    // 非流式请求
    rpc ForwardChat(ForwardRequest) returns (ForwardResponse);

    // 流式请求
    rpc ForwardChatStream(ForwardRequest) returns (stream StreamChunk);
}

message ForwardRequest {
    // 加密的 Provider Key
    bytes encrypted_key = 1;
    bytes key_nonce = 2;
    string organization_id = 3;  // 用于查找 DEK

    // 请求信息
    string provider_type = 4;    // openai/anthropic/...
    string base_url = 5;
    string endpoint = 6;         // /v1/chat/completions
    bytes request_body = 7;
    map<string, string> headers = 8;

    // 追踪信息
    string log_id = 9;
    string trace_id = 10;
}

message ForwardResponse {
    int32 status_code = 1;
    bytes body = 2;
    map<string, string> headers = 3;
}

message StreamChunk {
    bytes data = 1;
    bool done = 2;
    string error = 3;
}
```

### 6.3 Sidecar 架构

```
┌───────────────────────────────────────────────────────────┐
│                  Decryption Sidecar                       │
├───────────────────────────────────────────────────────────┤
│                                                           │
│  ┌─────────────┐    ┌─────────────┐    ┌─────────────┐   │
│  │ gRPC Server │───►│  Decryptor  │───►│  Forwarder  │   │
│  └─────────────┘    └─────────────┘    └─────────────┘   │
│        ▲                   │                   │          │
│        │                   ▼                   ▼          │
│        │            ┌─────────────┐    ┌─────────────┐   │
│        │            │ Master Key  │    │ HTTP Client │   │
│        │            │  Provider   │    │   Pool      │   │
│        │            └─────────────┘    └─────────────┘   │
│        │                                       │          │
│        │                                       ▼          │
│        │                              ┌─────────────┐     │
│        └──────────────────────────────│   Response  │     │
│                                       └─────────────┘     │
│                                                           │
└───────────────────────────────────────────────────────────┘
         │
         │ 只读取 Master Key (启动时)
         ▼
┌─────────────────┐
│  /etc/orthic/   │
│  master-key     │
└─────────────────┘
```

### 6.4 安全特性

```rust
// sidecar/src/decryptor.rs

/// 解密并立即使用，明文不离开此函数
async fn decrypt_and_forward(
    req: ForwardRequest,
    master_key: &MasterKeyProvider,
    http_client: &HttpClient,
) -> Result<ForwardResponse> {
    // 1. 解密 Provider Key (在栈上，不 clone)
    let plaintext_key = {
        let encrypted = EncryptedData {
            ciphertext: req.encrypted_key,
            nonce: req.key_nonce.try_into()?,
        };
        master_key.decrypt(&encrypted).await?
        // SecretString，自动 zeroize
    };

    // 2. 构建请求 (明文 Key 仅在此 scope)
    let response = {
        let auth_header = format!("Bearer {}", plaintext_key.expose_secret());

        http_client
            .post(&format!("{}{}", req.base_url, req.endpoint))
            .header("Authorization", auth_header)
            .header("Content-Type", "application/json")
            .body(req.request_body)
            .send()
            .await?
    };
    // plaintext_key 在此被 drop 并 zeroize

    // 3. 返回响应
    Ok(ForwardResponse {
        status_code: response.status().as_u16() as i32,
        body: response.bytes().await?.to_vec(),
        headers: extract_headers(&response),
    })
}
```

### 6.5 部署模式

```yaml
# K8s 部署：Gateway + Sidecar 同 Pod

apiVersion: apps/v1
kind: Deployment
metadata:
  name: airlock-gateway
spec:
  template:
    spec:
      containers:
        # 主容器：Gateway
        - name: gateway
          image: orthic/airlock-gateway:latest
          ports:
            - containerPort: 8080
          env:
            - name: SIDECAR_ADDR
              value: "127.0.0.1:50051"

        # Sidecar 容器：Decryption
        - name: decryption-sidecar
          image: orthic/decryption-sidecar:latest
          ports:
            - containerPort: 50051
          volumeMounts:
            - name: master-key
              mountPath: /etc/orthic
              readOnly: true
          securityContext:
            readOnlyRootFilesystem: true
            allowPrivilegeEscalation: false

      volumes:
        - name: master-key
          secret:
            secretName: orthic-master-key
```

---

## 七、API 设计

### 7.1 Virtual Key 管理 API

```
# 创建 Virtual Key
POST /api/admin/virtual-keys
{
    "provider_id": "prov_xxx",
    "name": "OpenAI Production Key 1",
    "api_key": "sk-proj-xxx...",        // 明文，后端加密存储
    "weight": 100,
    "priority": 0,
    "rate_limit_rpm": 1000,
    "max_cost_usd": 100.00
}

# 列出 Virtual Keys
GET /api/admin/virtual-keys?provider_id=prov_xxx

# 更新 Virtual Key
PATCH /api/admin/virtual-keys/{id}
{
    "name": "OpenAI Production Key 1 (Updated)",
    "weight": 50,
    "enabled": false
}

# 轮换 Key (更新 api_key)
POST /api/admin/virtual-keys/{id}/rotate
{
    "api_key": "sk-proj-new-xxx..."     // 新的明文 Key
}

# 删除 Virtual Key
DELETE /api/admin/virtual-keys/{id}

# 获取使用统计
GET /api/admin/virtual-keys/{id}/usage?period=7d
```

### 7.2 Route 配置 API 更新

```
# 更新 Route 绑定的 Virtual Keys
PATCH /api/admin/routes/{id}/config
{
    "virtual_key_ids": ["vk_001", "vk_002", "vk_003"],
    "key_selection_mode": "weighted"
}
```

---

## 八、迁移方案

### 8.1 兼容性

现有 `providers.api_key_encrypted` 保持不变，新增 `virtual_keys` 作为可选抽象层：

```
迁移前:
Route → Provider (api_key_encrypted)

迁移后 (可选):
Route → Virtual Keys → Provider
      或
Route → Provider (保持原有方式)
```

### 8.2 迁移步骤

1. **Phase 1**: 添加 `virtual_keys` 表和 API (不影响现有功能)
2. **Phase 2**: 添加 Sidecar 支持 (可配置开关)
3. **Phase 3**: 逐步迁移现有 Provider Key 到 Virtual Key
4. **Phase 4**: 废弃 `providers.api_key_encrypted` (可选)

---

## 九、配置示例

```yaml
# airlock.yaml

encryption:
  enabled: true
  dek_strategy: organization
  master_key_source: file
  master_key_file: "/etc/orthic/master-key"

# Sidecar 配置
sidecar:
  enabled: true
  address: "127.0.0.1:50051"
  timeout_ms: 30000
  # 如果 Sidecar 不可用，是否 fallback 到主进程解密
  fallback_to_inline: false
```

---

## 十、监控与告警

### 10.1 指标

```
# Virtual Key 选择
orthic_virtual_key_selected_total{vk_id, provider, mode}

# Per-Key 限额
orthic_virtual_key_rate_limit_hit_total{vk_id}
orthic_virtual_key_cost_usd{vk_id}
orthic_virtual_key_cost_limit_percent{vk_id}

# 健康状态
orthic_virtual_key_health{vk_id, status}
orthic_virtual_key_error_total{vk_id, error_type}

# Sidecar
orthic_sidecar_request_total{status}
orthic_sidecar_latency_seconds{quantile}
orthic_sidecar_decrypt_total{status}
```

### 10.2 告警规则

```yaml
# 成本告警
- alert: VirtualKeyCostHigh
  expr: orthic_virtual_key_cost_limit_percent > 0.8
  for: 5m
  labels:
    severity: warning
  annotations:
    summary: "Virtual Key {{ $labels.vk_id }} 成本使用超过 80%"

# 健康告警
- alert: VirtualKeyUnhealthy
  expr: orthic_virtual_key_health{status="unhealthy"} == 1
  for: 1m
  labels:
    severity: critical
  annotations:
    summary: "Virtual Key {{ $labels.vk_id }} 健康状态异常"

# Sidecar 告警
- alert: SidecarHighLatency
  expr: histogram_quantile(0.99, orthic_sidecar_latency_seconds) > 1
  for: 5m
  labels:
    severity: warning
```

---

## 十一、实现优先级

| 优先级 | 功能 | 预计工作量 |
|-------|------|-----------|
| P0 | Virtual Key 数据模型和 CRUD | 2-3 天 |
| P0 | Virtual Key 选择器 (轮换策略) | 1-2 天 |
| P1 | Per-Key 限额 (RPM/Cost) | 2 天 |
| P1 | Decryption Sidecar | 3-4 天 |
| P2 | 健康检查和自动降级 | 1-2 天 |
| P2 | 监控指标和告警 | 1 天 |
| P3 | Console UI | 2-3 天 |

---

## 十二、开放问题

1. **Sidecar 通信加密**：Gateway ↔ Sidecar 是否需要 mTLS？
   - 同 Pod 内可用 localhost，风险较低
   - 跨 Pod 部署需要 mTLS

2. **DEK 存储位置**：
   - 当前：PostgreSQL
   - Sidecar 方案：是否需要 Sidecar 直连 DB 读取 DEK？
   - 建议：Gateway 传递 encrypted_dek 给 Sidecar

3. **Fallback 策略**：
   - Sidecar 不可用时，是否允许 Gateway 直接解密？
   - 建议：可配置，高安全场景禁用 fallback

4. **Key 轮换触发**：
   - 手动轮换 vs 自动轮换（定时/成本触发）
   - 建议：先实现手动，后续可加自动
