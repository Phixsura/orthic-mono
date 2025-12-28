# 负载均衡设计方案

## 1. 背景

当前架构中，一个 Endpoint 只能关联一个 Provider。这在生产环境中存在以下问题：

1. **单点故障**：Provider 不可用时请求失败
2. **无法分流**：高流量场景下无法分散到多个 Provider
3. **成本优化受限**：无法根据成本动态选择 Provider
4. **无健康检查**：无法自动剔除故障 Provider

## 2. 设计目标

- 支持一个 Endpoint 关联多个 Provider
- 支持多种负载均衡策略（轮询、加权、优先级、最低延迟）
- 支持 Provider 健康检查和自动故障转移
- 与现有 fallback_endpoint 机制兼容
- 最小化数据库 schema 变更

## 3. 方案设计

### 3.1 数据模型

采用 **Endpoint Metadata 扩展方案**，无需新增数据库表：

```yaml
# Endpoint metadata 示例
load_balancing:
  enabled: true
  strategy: weighted_round_robin  # round_robin | weighted | priority | least_latency | random
  providers:
    - id: "prov_openai_1"
      weight: 50        # 权重 (weighted 策略使用)
      priority: 1       # 优先级 (priority 策略使用，数字越小优先级越高)
    - id: "prov_openai_2"
      weight: 30
      priority: 2
    - id: "prov_azure_1"
      weight: 20
      priority: 3
  health_check:
    enabled: true
    interval_secs: 30   # 健康检查间隔
    timeout_ms: 5000    # 超时时间
    failure_threshold: 3  # 连续失败次数后标记为不健康
    recovery_threshold: 2 # 连续成功次数后恢复
  retry:
    max_attempts: 3     # 最大重试次数（跨 Provider）
    retry_on: [timeout, unavailable, rate_limited]  # 触发重试的错误类型
```

### 3.2 负载均衡策略

| 策略 | 说明 | 适用场景 |
|-----|------|---------|
| `round_robin` | 轮询，依次选择每个 Provider | 各 Provider 能力相当 |
| `weighted` | 加权轮询，按权重分配流量 | Provider 能力不同 |
| `priority` | 优先级，按优先级顺序尝试 | 主备模式 |
| `least_latency` | 最低延迟，选择历史延迟最低的 | 延迟敏感场景 |
| `random` | 随机选择 | 简单分流 |

### 3.3 架构设计

```
┌─────────────────────────────────────────────────────────────┐
│                       Request Flow                          │
├─────────────────────────────────────────────────────────────┤
│                                                             │
│  Request                                                    │
│     │                                                       │
│     ▼                                                       │
│  ┌─────────────────┐                                        │
│  │   AuthHandler   │  解析 API Key + Endpoint               │
│  └────────┬────────┘                                        │
│           │                                                 │
│           ▼                                                 │
│  ┌─────────────────┐     ┌──────────────────┐              │
│  │ LoadBalancer    │────▶│  ProviderPool    │              │
│  │                 │     │  - Provider 1 ✓  │              │
│  │  - Strategy     │     │  - Provider 2 ✓  │              │
│  │  - HealthCheck  │     │  - Provider 3 ✗  │              │
│  └────────┬────────┘     └──────────────────┘              │
│           │                                                 │
│           ▼ select()                                        │
│  ┌─────────────────┐                                        │
│  │   Forwarder     │  转发请求到选中的 Provider              │
│  └────────┬────────┘                                        │
│           │                                                 │
│           ▼ on_error()                                      │
│  ┌─────────────────┐                                        │
│  │  Retry/Failover │  失败时选择下一个 Provider              │
│  └────────┬────────┘                                        │
│           │                                                 │
│           ▼                                                 │
│  ┌─────────────────┐                                        │
│  │ Fallback Chain  │  所有 Provider 失败 → 尝试 fallback    │
│  └─────────────────┘                                        │
│                                                             │
└─────────────────────────────────────────────────────────────┘
```

### 3.4 核心模块

#### 3.4.1 LoadBalancer Trait

```rust
/// 负载均衡器 trait
#[async_trait]
pub trait LoadBalancer: Send + Sync {
    /// 选择一个可用的 Provider
    fn select(&self, providers: &[ProviderState]) -> Option<&Provider>;

    /// 记录请求结果（用于 least_latency 策略）
    fn record_result(&self, provider_id: &str, latency_ms: u64, success: bool);

    /// 获取策略名称
    fn strategy(&self) -> &'static str;
}
```

#### 3.4.2 ProviderPool

```rust
/// Provider 池，管理 Endpoint 关联的所有 Provider
pub struct ProviderPool {
    /// Endpoint ID
    endpoint_id: String,
    /// Provider 列表及其状态
    providers: Vec<ProviderState>,
    /// 负载均衡策略
    balancer: Box<dyn LoadBalancer>,
    /// 健康检查配置
    health_config: HealthCheckConfig,
}

/// Provider 状态
pub struct ProviderState {
    pub provider: Provider,
    pub weight: u32,
    pub priority: u32,
    pub healthy: AtomicBool,
    pub last_check: AtomicU64,
    pub consecutive_failures: AtomicU32,
    pub avg_latency_ms: AtomicU64,
}
```

#### 3.4.3 HealthChecker

```rust
/// 健康检查器
pub struct HealthChecker {
    /// 检查间隔
    interval: Duration,
    /// 超时时间
    timeout: Duration,
    /// 连续失败阈值
    failure_threshold: u32,
    /// 恢复阈值
    recovery_threshold: u32,
}

impl HealthChecker {
    /// 执行健康检查（发送 lightweight 请求）
    async fn check(&self, provider: &Provider) -> bool;

    /// 启动后台健康检查任务
    fn start_background_checks(&self, pool: Arc<ProviderPool>);
}
```

### 3.5 配置示例

#### 开发环境 (单 Provider)
```yaml
# 无需配置，保持向后兼容
# endpoint.provider_id 直接使用
```

#### 生产环境 (多 Provider + 负载均衡)
```yaml
# Endpoint metadata
load_balancing:
  enabled: true
  strategy: weighted
  providers:
    - id: "prov_openai_primary"
      weight: 60
      priority: 1
    - id: "prov_openai_secondary"
      weight: 40
      priority: 2
  health_check:
    enabled: true
    interval_secs: 30
  retry:
    max_attempts: 2
```

#### 主备模式
```yaml
load_balancing:
  enabled: true
  strategy: priority
  providers:
    - id: "prov_main"
      priority: 1   # 主 Provider
    - id: "prov_backup"
      priority: 2   # 备用，仅在主不可用时使用
  health_check:
    enabled: true
```

### 3.6 实现步骤

#### Phase 1: 核心模块 (airlock-gateway/src/lb/)
1. `mod.rs` - 模块导出
2. `strategy.rs` - 负载均衡策略实现
3. `pool.rs` - ProviderPool 实现
4. `health.rs` - 健康检查实现
5. `config.rs` - 配置解析

#### Phase 2: 集成
1. 修改 `AuthContext` 支持多 Provider
2. 修改 `PipelineProcessor` 使用 LoadBalancer
3. 修改 `hooks.rs` 中的 forward 逻辑
4. 添加 metrics 记录

#### Phase 3: API 支持
1. Management API 支持配置负载均衡
2. 健康状态查询 API

### 3.7 向后兼容性

| 场景 | 行为 |
|-----|------|
| 无 `load_balancing` 配置 | 使用 `endpoint.provider_id`，单 Provider 模式 |
| `load_balancing.enabled: false` | 同上 |
| `load_balancing.enabled: true` 但 `providers` 为空 | 使用 `endpoint.provider_id` |
| 配置的 Provider 不存在 | 跳过该 Provider，记录警告日志 |

### 3.8 Metrics

新增指标：

| 指标 | 类型 | 标签 | 说明 |
|-----|------|------|------|
| `airlock_lb_provider_selected_total` | Counter | endpoint_id, provider_id, strategy | Provider 被选中次数 |
| `airlock_lb_provider_healthy` | Gauge | endpoint_id, provider_id | Provider 健康状态 (1=健康, 0=不健康) |
| `airlock_lb_failover_total` | Counter | endpoint_id, from_provider, to_provider | 故障转移次数 |
| `airlock_lb_all_providers_exhausted_total` | Counter | endpoint_id | 所有 Provider 都失败的次数 |

### 3.9 与现有功能的关系

```
┌─────────────────────────────────────────────────────────────┐
│                    Resilience Layers                        │
├─────────────────────────────────────────────────────────────┤
│                                                             │
│  Layer 1: Load Balancing (本设计)                            │
│  ├── 同一 Endpoint 内的多 Provider 分流                      │
│  ├── 策略选择 + 健康检查                                     │
│  └── 失败时尝试下一个 Provider                               │
│                                                             │
│  Layer 2: Retry (现有)                                       │
│  ├── 单个 Provider 内的重试                                  │
│  ├── 指数退避                                               │
│  └── 可重试错误类型判断                                      │
│                                                             │
│  Layer 3: Fallback Endpoint (现有)                           │
│  ├── 所有 Provider 失败后切换 Endpoint                       │
│  ├── 用于不同模型的降级                                      │
│  └── 例: gpt-4 → gpt-3.5-turbo                              │
│                                                             │
└─────────────────────────────────────────────────────────────┘
```

### 3.10 风险与缓解

| 风险 | 缓解措施 |
|-----|---------|
| 健康检查增加开销 | 可配置间隔，默认 30s；可完全禁用 |
| 复杂度增加 | 无配置时自动降级为单 Provider 模式 |
| 状态同步问题 | 使用原子操作，无需分布式锁 |
| Provider 配置变更 | CachedStore 已有 Redis Pub/Sub 失效机制 |

## 4. 实现计划

| 阶段 | 任务 | 预计文件变更 |
|-----|------|-------------|
| 1 | 创建 lb 模块 (strategy, pool) | 新增 4 个文件 |
| 2 | 添加 HealthChecker | 新增 1 个文件 |
| 3 | 集成到 AuthHandler | 修改 2 个文件 |
| 4 | 集成到 hooks/forwarder | 修改 2 个文件 |
| 5 | 添加 Metrics | 修改 1 个文件 |
| 6 | 文档 & 测试 | 新增测试文件 |

## 5. 配置参考

### 5.1 YAML 配置 (全局默认)

```yaml
# airlock.yaml
load_balancing:
  default_strategy: round_robin
  health_check:
    enabled: true
    interval_secs: 30
    timeout_ms: 5000
    failure_threshold: 3
    recovery_threshold: 2
```

### 5.2 API 创建 Endpoint

```bash
curl -X POST /api/v1/endpoints \
  -H "X-Owner-Id: org_123" \
  -d '{
    "name": "gpt-4-balanced",
    "model": "gpt-4",
    "provider_id": "prov_primary",  # 主 Provider（向后兼容）
    "metadata": {
      "load_balancing": {
        "enabled": true,
        "strategy": "weighted",
        "providers": [
          {"id": "prov_primary", "weight": 60},
          {"id": "prov_secondary", "weight": 40}
        ]
      }
    }
  }'
```

## 6. 总结

本方案通过扩展 Endpoint metadata 实现负载均衡，具有以下特点：

1. **零 Schema 变更**：利用现有 metadata 字段
2. **向后兼容**：无配置时行为不变
3. **灵活策略**：支持 5 种负载均衡算法
4. **自动恢复**：健康检查 + 故障转移
5. **可观测**：完整的 Metrics 支持
6. **分层设计**：与现有 Retry/Fallback 机制互补
