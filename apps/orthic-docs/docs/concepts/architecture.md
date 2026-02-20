# 架构总览

本文档解释 Orthic Gateway 的架构设计，以及每个设计决策带来的具体价值。

## Orthic 解决什么问题？

当企业开始大规模使用 LLM 时，会遇到以下问题：

| 问题 | 痛点 | 没有 Gateway 的后果 |
|------|------|---------------------|
| **成本失控** | 各团队直接调用 OpenAI，无法统一监控 | 月底账单超预期 10 倍 |
| **密钥泄露** | API Key 散落在各个代码仓库 | 一个 Key 泄露，所有人受影响 |
| **无法审计** | 不知道谁在什么时候调了什么 | 合规检查无法通过 |
| **单点故障** | 直接依赖 OpenAI，它挂了你就挂了 | 业务中断 |
| **数据泄露** | 敏感信息直接发给 LLM | 隐私合规风险 |

**Orthic 是一个位于业务系统和 LLM Provider 之间的代理层，解决上述所有问题。**

## 核心架构

```mermaid
flowchart LR
    subgraph 业务系统
        A[App A]
        B[App B]
        C[App C]
    end

    subgraph Gateway
        Auth[认证]
        Quota[配额检查]
        PII[PII 检测]
        Route[路由选择]
        Sidecar[Sidecar 转发<br/>密钥隔离]
        Audit[审计日志]

        Auth --> Quota
        Auth --> PII
        PII --> Route
        Quota --> Route
        Route --> Sidecar
        Sidecar --> Audit
    end

    subgraph Providers[LLM Providers]
        OpenAI[OpenAI]
        Anthropic[Anthropic]
        Azure[Azure]
    end

    A --> Auth
    B --> Auth
    C --> Auth

    Sidecar --> OpenAI
    Sidecar --> Anthropic
    Sidecar --> Azure
```

## 组件职责

### Gateway（核心代理）

**它做什么**：接收所有 LLM 请求，执行认证、限流、路由、审计。

**你获得什么**：
- 统一入口，所有请求都经过一个地方
- 每个请求都有完整的审计记录
- 配额超限自动拒绝，避免成本失控

```mermaid
flowchart LR
    请求 --> 认证 --> 配额 --> PII检测 --> 路由 --> 转发 --> 审计 --> 响应
```

### Sidecar（密钥隔离）

**它做什么**：独立进程，专门负责解密 Provider Key 并转发请求。

**你获得什么**：
- Gateway 进程永远不接触明文 Provider Key
- 即使 Gateway 被攻破，攻击者也拿不到 OpenAI Key
- 满足金融级安全审计要求

详见 [Sidecar 架构](./sidecar.md)

### Console（管理平面）

**它做什么**：提供 API 管理 Route、API Key、Provider 等资源。

**你获得什么**：
- 配置变更即时生效（通过 Redis Pub/Sub）
- 完整的配置版本历史
- 不需要重启 Gateway

### Dashboard（可视化）

**它做什么**：Web 界面展示监控、配置、日志。

**你获得什么**：
- 实时查看 QPS、延迟、成本趋势
- 图形化配置 Route 和配额
- 搜索和分析审计日志

## 关键设计决策

### 决策 1：强制 Route，禁止直接指定模型

**设计**：请求中的 `model` 字段必须填写 Route 名称，不能直接填 `gpt-4o`。

**为什么这样设计**：

**场景：公司有 10 个业务系统，都在用 GPT-4**

#### 传统方式（直接调用）

```mermaid
flowchart LR
    subgraph 业务系统
        A["系统 A: model='gpt-4o'"]
        B["系统 B: model='gpt-4o'"]
        C["..."]
        J["系统 J: model='gpt-4o'"]
    end

    OpenAI[OpenAI API]

    A --> OpenAI
    B --> OpenAI
    C --> OpenAI
    J --> OpenAI
```

> ⚠️ **问题**：想换成 Claude？需要改 10 个系统的代码并重新部署。

#### Orthic 方式（通过 Route）

```mermaid
flowchart LR
    subgraph 业务系统
        A["系统 A: model='standard-llm'"]
        B["系统 B: model='standard-llm'"]
        C["..."]
        J["系统 J: model='standard-llm'"]
    end

    subgraph Route["Route: standard-llm"]
        Config1["provider: openai<br/>model: gpt-4o"]
    end

    subgraph 修改后["Route: standard-llm (修改后)"]
        Config2["provider: anthropic<br/>model: claude-3-opus"]
    end

    A --> Route
    B --> Route
    C --> Route
    J --> Route

    Route -.->|修改配置| 修改后
```

> ✅ **结果**：在 Console 修改 Route 配置，10 个系统自动切换，无需改代码。

**你获得什么**：
1. 模型切换只需修改配置，业务代码零改动
2. 按 Route 统计成本，而非按模型，更容易归属到业务
3. 每个 Route 独立的配额和安全策略

### 决策 2：Sidecar 进程隔离

**设计**：Provider Key 的解密和请求转发在独立的 Sidecar 进程中完成。

**为什么这样设计**：

#### 传统架构（单进程）

```mermaid
flowchart LR
    subgraph Gateway[Gateway 单进程]
        Decrypt[解密 Key] --> PlainKey["明文 Key<br/>sk-xxx"] --> HTTP[HTTP 请求]
    end

    Attacker[🔓 攻击者]
    Attacker -.->|获取进程内存| PlainKey

    style Attacker fill:#f66,stroke:#333
    style PlainKey fill:#faa,stroke:#333
```

> ⚠️ 攻击者获取进程内存就能拿到所有 Key

#### Orthic 架构（进程隔离）

```mermaid
flowchart LR
    subgraph Gateway[Gateway 进程]
        EncKey["加密的 Key<br/>(无法使用)"]
    end

    subgraph Sidecar[Sidecar 进程]
        Decrypt["解密 + 转发<br/>最小权限运行"]
    end

    LLM[LLM API]

    EncKey -->|"加密传输"| Decrypt
    Decrypt --> LLM

    Attacker[🔓 攻击者]
    Attacker -.->|攻破 Gateway| EncKey
    Attacker -.-x|无法访问| Decrypt

    style Attacker fill:#f66,stroke:#333
    style EncKey fill:#afa,stroke:#333
    style Decrypt fill:#afa,stroke:#333
```

> ✅ 攻击者攻破 Gateway 只能拿到加密的 Key，Sidecar 只能访问 LLM API，无法反向访问内网

**你获得什么**：
1. Gateway 被攻破时，Provider Key 仍然安全
2. 满足"职责分离"的合规要求
3. Sidecar 可以运行在更受限的沙箱环境

### 决策 3：两级缓存 + 实时失效

**设计**：L1 本地缓存（Moka）+ L2 Redis 缓存，配置变更时通过 Pub/Sub 即时失效。

**为什么这样设计**：

**场景**：Gateway 部署 10 个实例，管理员修改了 Route 配置

> ⚠️ 没有实时失效时，各实例缓存了旧配置 5 分钟后才更新，用户请求随机打到不同实例，行为不一致

#### 两级缓存查询流程

```mermaid
flowchart TB
    subgraph Gateway["Gateway 实例"]
        Query[查询请求]
        L1["L1: Moka 本地缓存<br/>TTL: 300s | 容量: 10,000"]
        L1Hit{L1 命中?}
        Return1[返回数据]
    end

    subgraph Redis["L2: Redis 分布式缓存"]
        Cache["Provider Cache | ApiKey Cache | Route Cache"]
        L2Hit{L2 命中?}
        Return2[返回数据<br/>回填 L1]
    end

    subgraph PG["PostgreSQL"]
        DB["持久化存储<br/>Source of Truth"]
        Return3[返回数据<br/>回填 L1 + L2]
    end

    Query --> L1
    L1 --> L1Hit
    L1Hit -->|命中| Return1
    L1Hit -->|未命中| Cache
    Cache --> L2Hit
    L2Hit -->|命中| Return2
    L2Hit -->|未命中| DB
    DB --> Return3
```

#### 实时失效流程

```mermaid
flowchart TB
    Console[Console 修改配置]
    PG[(PostgreSQL<br/>持久化)]
    Redis["Redis Pub/Sub<br/>Channel: orthic:invalidate<br/>Message: {'type': 'route', 'id': 'rt_xxx'}"]

    subgraph Gateways[所有 Gateway 实例]
        G1["Gateway 1<br/>订阅消息 → 清除 L1"]
        G2["Gateway 2<br/>订阅消息 → 清除 L1"]
        G3["Gateway 3<br/>订阅消息 → 清除 L1"]
        GN["Gateway N<br/>订阅消息 → 清除 L1"]
    end

    Console --> PG
    PG --> Redis
    Redis --> G1
    Redis --> G2
    Redis --> G3
    Redis --> GN
```

> ✅ 下一个请求会从 L2 或数据库加载最新配置，所有实例行为立即一致

**你获得什么**：
1. 配置变更秒级生效，无需重启
2. 多实例行为一致，不会出现"有的实例限流有的不限"
3. 本地缓存保证高性能（< 1ms），不是每次请求都查数据库

### 决策 4：可配置的处理流程

**设计**：请求处理流程可通过配置调整，无需修改代码。

**为什么这样设计**：

```mermaid
flowchart LR
    subgraph before[请求前处理]
        Auth[认证]
        Security[安全检查]
        Quota[配额检查]
    end

    subgraph forward[转发]
        Forward[发送到 Provider]
    end

    subgraph after[响应后处理]
        Usage[用量统计]
        Audit[审计日志]
    end

    before --> forward --> after
```

**你获得什么**：
1. 通过 Console 配置启用/禁用某些检查
2. 安全检查和配额检查可并行执行，降低延迟
3. 不同 Route 可以配置不同的处理流程

## 核心概念

### 资源层级

Orthic 采用层级化的资源管理模型：

```mermaid
flowchart TB
    subgraph 组织层["组织 (Organization)"]
        Org["你的公司/团队"]
    end

    subgraph 工作区层["工作区 (Workspace)"]
        WS1["生产环境"]
        WS2["测试环境"]
    end

    subgraph 资源层["核心资源"]
        Route["Route<br/>API 入口"]
        Provider["Provider<br/>LLM 提供商"]
        ApiKey["API Key<br/>访问凭证"]
    end

    Org --> WS1
    Org --> WS2
    WS1 --> Route
    WS1 --> Provider
    WS1 --> ApiKey
```

| 概念 | 说明 | 你如何使用 |
|------|------|----------|
| **Organization** | 顶级隔离单元，通常是你的公司 | 管理员在 Console 创建 |
| **Workspace** | 项目/环境隔离，如"生产"、"测试" | 按项目或环境划分 |
| **Route** | 业务系统调用的 API 入口名称 | 在代码中使用，如 `model="finance-bot"` |
| **Provider** | LLM 提供商配置 | 在 Console 配置 OpenAI、Anthropic 等 |
| **API Key** | 业务系统的访问凭证 | 在代码中设置为 `Authorization: Bearer sk-air-xxx` |

## 请求流程

### 一个请求的完整旅程

```mermaid
sequenceDiagram
    autonumber
    participant Client as 你的应用
    participant Gateway as Orthic Gateway
    participant LLM as LLM Provider

    Client->>Gateway: POST /v1/chat/completions<br/>Authorization: Bearer sk-air-xxx<br/>{"model": "finance-bot", ...}

    Note over Gateway: ① 认证：验证 API Key<br/>② 安全检查：PII 检测、注入防护<br/>③ 配额检查：确认未超限<br/>④ 路由：根据 "finance-bot" 找到对应 Provider

    Gateway->>LLM: 转发到 OpenAI/Anthropic/Azure
    LLM-->>Gateway: 响应

    Note over Gateway: ⑤ 统计用量和成本<br/>⑥ 记录审计日志

    Gateway-->>Client: 返回响应
```

### 你看到的效果

| 步骤 | 发生了什么 | 你获得什么 |
|------|-----------|----------|
| 认证 | Gateway 验证你的 API Key | 只有授权的请求才能通过 |
| 安全检查 | 检测敏感信息和恶意内容 | 防止数据泄露和提示注入 |
| 配额检查 | 确认请求在配额范围内 | 避免单个应用消耗过多资源 |
| 路由 | 根据 Route 名称找到实际 Provider | 切换 Provider 无需改代码 |
| 用量统计 | 记录 Token 数和成本 | 精确的成本归属和报表 |
| 审计日志 | 记录完整请求信息 | 满足合规审计要求 |

## 部署架构

### 最小部署（开发/测试）

```mermaid
flowchart TB
    subgraph Docker["单机 Docker"]
        Gateway[Gateway]
        Console[Console]
        Redis[(Redis)]
        PG[(PostgreSQL)]

        Gateway --> PG
        Gateway --> Redis
        Console --> PG
        Console --> Redis
    end
```

### 生产部署（高可用）

```mermaid
flowchart TB
    LB[Load Balancer]

    subgraph K8s["Kubernetes"]
        subgraph Gateways["Gateway Pods (HPA: 3-20 replicas)"]
            G1["Gateway + Sidecar"]
            G2["Gateway + Sidecar"]
            G3["Gateway + Sidecar"]
            GN["..."]
        end

        subgraph Storage["持久化层"]
            PG[("PostgreSQL<br/>Primary + Standby")]
            Redis[("Redis Cluster<br/>3 nodes")]
        end
    end

    LB --> G1
    LB --> G2
    LB --> G3
    LB --> GN

    G1 --> PG
    G1 --> Redis
    G2 --> PG
    G2 --> Redis
    G3 --> PG
    G3 --> Redis
```

## 性能特性

| 指标 | 数值 | 说明 |
|------|------|------|
| Gateway 额外延迟 | < 20ms | 认证+配额+审计 |
| 单实例 QPS | 1000+ | 取决于 CPU |
| 配置生效时间 | < 1s | Pub/Sub 即时通知 |
| 日志写入 | 异步 | 不阻塞请求响应 |

## 下一步

| 你想了解 | 文档 |
|----------|------|
| Sidecar 如何保护密钥安全 | [Sidecar 架构](./sidecar.md) |
| Route 和 RouteConfig 的设计原理 | [Route 配置](./route-config.md) |
| 请求处理的详细流程 | [请求流程](./request-flow.md) |
| 实际部署 Gateway | [快速开始](../getting-started/quickstart.md) |
