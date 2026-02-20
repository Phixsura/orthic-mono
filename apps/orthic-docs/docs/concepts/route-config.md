# Route 与 RouteConfig

Route 是 Orthic 的核心概念。理解 Route 是使用 Orthic 的关键。

> **协议参考**：本文档介绍 Route 的设计理念和使用场景。完整的配置字段参考请见 [Route Protocol 配置规范](./route-protocol.md)。

---

## 为什么需要 Route？

### 场景：没有 Route 的困境

假设你的团队直接调用 LLM Provider：

```python
# 团队 A 的代码
client.chat.completions.create(model="gpt-4o", ...)

# 团队 B 的代码
client.chat.completions.create(model="gpt-4o", ...)

# 团队 C 的代码
client.chat.completions.create(model="gpt-4o", ...)
```

**你会遇到这些问题**：

| 问题 | 场景 | 后果 |
|------|------|------|
| **成本失控** | 谁用了多少 Token？无法区分 | 月底账单 $50,000，不知道谁贡献的 |
| **无法限流** | 某个服务 bug 导致无限循环调用 | 一小时烧掉 $10,000 |
| **切换困难** | 想从 GPT-4o 切到 Claude-3 | 需要改所有代码，协调多个团队 |
| **安全缺失** | 用户输入直接发给 LLM | 敏感信息泄露，无法审计 |
| **无法灰度** | 新模型表现如何？| 要么全切要么不切，风险大 |

### Route 如何解决

```
┌─────────────────────────────────────────────────────────────────────────┐
│                         使用 Route 后                                    │
├─────────────────────────────────────────────────────────────────────────┤
│                                                                          │
│   团队 A                团队 B                团队 C                     │
│   ┌─────────┐          ┌─────────┐          ┌─────────┐                 │
│   │ model=  │          │ model=  │          │ model=  │                 │
│   │"team-a" │          │"team-b" │          │"team-c" │                 │
│   └────┬────┘          └────┬────┘          └────┬────┘                 │
│        │                    │                    │                       │
│        └────────────────────┼────────────────────┘                       │
│                             ▼                                            │
│                      ┌─────────────┐                                     │
│                      │   Gateway   │                                     │
│                      └──────┬──────┘                                     │
│                             │                                            │
│       ┌─────────────────────┼─────────────────────┐                      │
│       ▼                     ▼                     ▼                      │
│   ┌─────────┐          ┌─────────┐          ┌─────────┐                 │
│   │ Route   │          │ Route   │          │ Route   │                 │
│   │ team-a  │          │ team-b  │          │ team-c  │                 │
│   ├─────────┤          ├─────────┤          ├─────────┤                 │
│   │RPM: 100 │          │RPM: 500 │          │RPM: 50  │                 │
│   │$100/天  │          │$500/天  │          │$50/天   │                 │
│   │PII: on  │          │PII: off │          │PII: on  │                 │
│   └────┬────┘          └────┬────┘          └────┬────┘                 │
│        │                    │                    │                       │
│        └────────────────────┼────────────────────┘                       │
│                             ▼                                            │
│                      ┌─────────────┐                                     │
│                      │   OpenAI    │  ← 底层 Provider 统一管理            │
│                      └─────────────┘                                     │
│                                                                          │
│   你获得：                                                                │
│   ✓ 按团队统计用量和成本                                                 │
│   ✓ 每个团队独立限流                                                     │
│   ✓ 修改 Route 配置即可切换模型，团队代码无需变更                        │
│   ✓ 按需启用安全检测                                                     │
│   ✓ 完整的审计日志                                                       │
│                                                                          │
└─────────────────────────────────────────────────────────────────────────┘
```

**核心价值**：Route 是请求与 Provider 之间的"管控层"，所有策略在这里统一定义和执行。

---

## Route vs RouteConfig

### 为什么要分开？

**问题**：如果 Route 直接包含配置，如何做到：

```
1. 测试新配置而不影响生产？
2. 出问题后秒级回滚？
3. A/B 测试不同的模型？
```

**解决方案**：Route 只是一个"名字"，RouteConfig 是具体的"配置版本"。

```
┌─────────────────────────────────────────────────────────────────────────┐
│                     Route 与 RouteConfig 的关系                          │
├─────────────────────────────────────────────────────────────────────────┤
│                                                                          │
│   Route: "finance-bot"                                                   │
│   ├── 是一个稳定的标识符                                                 │
│   ├── 客户端代码使用这个名字                                             │
│   └── 本身不包含业务配置                                                 │
│                                                                          │
│   RouteConfig: 具体的配置版本                                            │
│   ┌─────────────────────────────────────────────────────────────────┐   │
│   │                                                                   │   │
│   │   Version 1.0.0 (tag: stable)                                    │   │
│   │   ├── Provider: OpenAI                                           │   │
│   │   ├── Model: gpt-4-turbo                                         │   │
│   │   └── RPM: 100                                                   │   │
│   │                                                                   │   │
│   │   Version 1.1.0 (tag: latest)    ← 生产默认                      │   │
│   │   ├── Provider: OpenAI                                           │   │
│   │   ├── Model: gpt-4o              ← 升级了模型                    │   │
│   │   └── RPM: 150                   ← 提高了限额                    │   │
│   │                                                                   │   │
│   │   Version 1.2.0 (tag: canary)    ← 灰度测试中                    │   │
│   │   ├── Provider: Anthropic        ← 试验不同 Provider             │   │
│   │   ├── Model: claude-3-5-sonnet                                   │   │
│   │   └── RPM: 150                                                   │   │
│   │                                                                   │   │
│   └─────────────────────────────────────────────────────────────────┘   │
│                                                                          │
│   客户端调用：                                                            │
│   • model="finance-bot"       → 使用 latest (v1.1.0)                    │
│   • model="finance-bot:canary" → 使用 canary (v1.2.0) 测试              │
│   • model="finance-bot:stable" → 使用 stable (v1.0.0) 保守版本          │
│                                                                          │
└─────────────────────────────────────────────────────────────────────────┘
```

### 这解决了什么？

| 场景 | 传统方式 | Route + RouteConfig |
|------|----------|---------------------|
| **测试新配置** | 修改配置 → 影响所有用户 | 创建新版本 → tag: canary → 部分流量测试 |
| **发现问题回滚** | 回滚代码 → 重新部署 → 分钟级 | 切换 tag → 秒级生效 |
| **A/B 测试模型** | 改代码支持多路径 → 复杂 | 两个版本各自 tag → 按 tag 调用 |
| **配置历史** | 无版本记录 | 所有版本保留，可追溯 |

---

## RouteConfig 完整配置

### 核心配置结构

```yaml
# ==================== 基本信息 ====================
name: finance-bot          # Route 名称
version: 1.2.0             # 语义化版本号
tag: latest                # 标签：latest | dev | canary | stable | 自定义

# ==================== 路由配置 ====================
# 决定请求发送到哪个 Provider 的哪个模型
routing:
  # 主 Provider（必填）
  provider: openai
  model: gpt-4o

  # 降级配置（可选）
  # 当主 Provider 失败时，按顺序尝试备选
  fallback:
    - provider: anthropic
      model: claude-3-5-sonnet
      conditions:           # 触发降级的条件
        - error_type: rate_limit
        - error_type: timeout
        - error_type: server_error

    - provider: azure
      model: gpt-4
      # 不指定 conditions 则接受所有错误

  # 负载均衡（可选）
  # 多个 Provider Key 轮询使用，突破单 Key 限额
  load_balance:
    strategy: weighted       # round_robin | weighted | least_latency
    provider_keys:
      - key_id: pkey_openai_1
        weight: 60           # 60% 流量
      - key_id: pkey_openai_2
        weight: 40           # 40% 流量

# ==================== 配额限制 ====================
# 防止成本失控和资源滥用
quota:
  # 频率限制
  rpm: 100                  # Requests Per Minute
  rpd: 10000                # Requests Per Day

  # Token 限制
  tpm: 100000               # Tokens Per Minute
  tpd: 10000000             # Tokens Per Day

  # 单次请求限制
  max_tokens: 4096          # 单次最大输出 Token
  max_input_tokens: 8192    # 单次最大输入 Token

  # 预算限制
  daily_budget_cents: 10000    # 每日预算 $100
  monthly_budget_cents: 100000 # 每月预算 $1,000

# ==================== 安全防护 ====================
# 保护敏感数据，防止滥用
guardrails:
  # 输入检测（请求发送前）
  input:
    # PII（个人身份信息）检测
    pii_detection: true
    pii_types:
      - email
      - phone
      - id_card
      - credit_card
      - address
    pii_action: redact       # block: 拒绝请求
                              # redact: 脱敏后发送
                              # log: 仅记录，不阻止

    # 提示注入检测
    injection_detection: true
    injection_action: block

    # 敏感词过滤
    sensitive_words:
      enabled: true
      action: block
      words:
        - "公司机密"
        - "内部资料"

  # 输出检测（响应返回前）
  output:
    pii_detection: true
    pii_action: redact

    # 责任相关内容检测
    liability_detection: true
    liability_action: warn    # warn: 添加免责声明

# ==================== 请求/响应转换 ====================
# 自动添加或修改请求内容
transform:
  request:
    # 注入系统提示词
    system_prompt: |
      You are a helpful financial assistant.
      Always provide accurate information.
      Never give specific investment advice.

    # 添加自定义 Header
    add_headers:
      X-Team: finance
      X-Environment: production

  response:
    # 自动添加免责声明
    add_disclaimer: true
    disclaimer_text: "This is AI-generated content for reference only."

# ==================== 日志配置 ====================
# 审计和调试
logging:
  level: full               # none: 不记录
                            # minimal: 仅元数据
                            # full: 完整内容

  include_content: true     # 是否记录请求/响应内容
  mask_pii: true            # 日志中脱敏 PII
  retention_days: 30        # 保留天数

# ==================== 缓存配置 ====================
# 减少重复请求成本
cache:
  enabled: true
  ttl_seconds: 3600         # 缓存有效期
  match_fields:             # 缓存匹配字段
    - model
    - messages
    - temperature
```

---

## 配置模块深入解释

### 路由配置：Provider 选择与降级

**你的需求**：主用 OpenAI，但 OpenAI 限流时自动切到 Anthropic。

```yaml
routing:
  provider: openai
  model: gpt-4o

  fallback:
    - provider: anthropic
      model: claude-3-5-sonnet
      conditions:
        - error_type: rate_limit    # OpenAI 429 限流
        - error_type: timeout       # 请求超时
```

**执行逻辑**：

```
┌──────────────────────────────────────────────────────────────────────────┐
│                          降级执行流程                                     │
├──────────────────────────────────────────────────────────────────────────┤
│                                                                           │
│   用户请求                                                                │
│       │                                                                   │
│       ▼                                                                   │
│   ┌─────────────────┐                                                     │
│   │ 尝试 OpenAI     │                                                     │
│   │ gpt-4o          │                                                     │
│   └────────┬────────┘                                                     │
│            │                                                              │
│     成功 ──┼── 失败 (429 Rate Limit)                                      │
│       │    │                                                              │
│       ▼    ▼                                                              │
│   返回响应  检查 fallback 条件                                            │
│            │                                                              │
│            │ error_type: rate_limit ✓ 匹配                                │
│            ▼                                                              │
│   ┌─────────────────┐                                                     │
│   │ 尝试 Anthropic  │                                                     │
│   │ claude-3-5-sonnet│                                                    │
│   └────────┬────────┘                                                     │
│            │                                                              │
│     成功 ──┼── 失败                                                       │
│       │    │                                                              │
│       ▼    ▼                                                              │
│   返回响应  无更多 fallback → 返回错误                                    │
│                                                                           │
│   你获得：                                                                 │
│   • 用户感知不到 Provider 切换                                            │
│   • 响应头 X-Provider-Used: anthropic 记录实际使用                        │
│   • 高可用性，单个 Provider 故障不影响服务                                │
│                                                                           │
└──────────────────────────────────────────────────────────────────────────┘
```

### 配额配置：为什么这些维度？

```yaml
quota:
  rpm: 100        # ① 请求频率
  tpm: 100000     # ② Token 流量
  rpd: 10000      # ③ 每日请求总量
  tpd: 10000000   # ④ 每日 Token 总量
  daily_budget_cents: 10000  # ⑤ 每日预算
```

**每个维度解决什么问题？**

| 维度 | 解决的问题 | 典型场景 |
|------|-----------|----------|
| **RPM** | 防止瞬时高频调用 | 循环 bug、DDoS |
| **TPM** | 防止瞬时大量 Token | 超长输入/输出 |
| **RPD** | 日请求总量控制 | 防止日积月累超支 |
| **TPD** | 日 Token 总量控制 | 综合成本控制 |
| **daily_budget** | 直接金额控制 | 最后的成本防线 |

**为什么需要多个维度？**

```
场景 1：只有 RPM
    问题：100 RPM，但每次请求 50K Token
    结果：100 × 50K = 5M Token/分钟，成本失控

场景 2：只有 daily_budget
    问题：$100/天预算，下午就用完了
    结果：下午服务不可用

Orthic 方案：多维度互补
    RPM 防止突发
    TPM 防止单次大请求
    RPD/TPD 防止累积
    daily_budget 作为最终兜底
```

### 安全防护：分层防御

```yaml
guardrails:
  input:
    pii_detection: true
    pii_action: redact
  output:
    pii_detection: true
    pii_action: redact
```

**为什么输入输出都要检测？**

```
┌──────────────────────────────────────────────────────────────────────────┐
│                        分层安全防御                                       │
├──────────────────────────────────────────────────────────────────────────┤
│                                                                           │
│   输入检测 (input guardrails)                                            │
│   ├── 目的：防止用户输入敏感信息到 LLM                                    │
│   ├── 场景："帮我分析这个客户信息：张三，身份证 110..."                   │
│   └── 处理：脱敏为 "[REDACTED]"，LLM 看不到真实数据                       │
│                                                                           │
│   输出检测 (output guardrails)                                           │
│   ├── 目的：防止 LLM 生成/泄露敏感信息                                    │
│   ├── 场景：LLM 在训练数据中记住了某些信息                                │
│   └── 处理：脱敏后再返回给用户                                            │
│                                                                           │
│   为什么两层都需要？                                                      │
│   ─────────────────                                                       │
│   • 输入检测保护 LLM 不接触敏感数据                                       │
│   • 输出检测防止 LLM 意外生成敏感内容                                     │
│   • 双重保护，任一层漏过仍有另一层兜底                                    │
│                                                                           │
└──────────────────────────────────────────────────────────────────────────┘
```

---

## 版本管理实践

### 发布流程

```
┌──────────────────────────────────────────────────────────────────────────┐
│                      推荐的发布流程                                       │
├──────────────────────────────────────────────────────────────────────────┤
│                                                                           │
│   Phase 1: 开发测试                                                       │
│   ┌─────────────────────────────────────────────────────────────────┐    │
│   │ # 创建新版本，tag 为 dev                                          │    │
│   │ POST /api/v1/routes/{id}/configs                                  │    │
│   │ { "version": "1.3.0", "tag": "dev", "config": {...} }            │    │
│   │                                                                   │    │
│   │ # 开发团队测试                                                    │    │
│   │ model="finance-bot:dev"                                          │    │
│   └─────────────────────────────────────────────────────────────────┘    │
│                            │                                              │
│                            ▼ 测试通过                                     │
│   Phase 2: 灰度验证                                                       │
│   ┌─────────────────────────────────────────────────────────────────┐    │
│   │ # 切换到 canary                                                   │    │
│   │ PUT /api/v1/routes/{id}/configs/{config_id}/tag                  │    │
│   │ { "tag": "canary" }                                              │    │
│   │                                                                   │    │
│   │ # 部分用户/服务测试                                               │    │
│   │ model="finance-bot:canary"                                       │    │
│   │                                                                   │    │
│   │ # 观察指标：成功率、延迟、成本                                    │    │
│   └─────────────────────────────────────────────────────────────────┘    │
│                            │                                              │
│                            ▼ 指标正常                                     │
│   Phase 3: 全量发布                                                       │
│   ┌─────────────────────────────────────────────────────────────────┐    │
│   │ # 提升为 latest（生产默认）                                       │    │
│   │ PUT /api/v1/routes/{id}/configs/{config_id}/tag                  │    │
│   │ { "tag": "latest" }                                              │    │
│   │                                                                   │    │
│   │ # 旧版本自动变为 previous（可选保留）                             │    │
│   │ # 所有使用 model="finance-bot" 的请求自动切换                     │    │
│   └─────────────────────────────────────────────────────────────────┘    │
│                                                                           │
│   Phase X: 出问题回滚                                                     │
│   ┌─────────────────────────────────────────────────────────────────┐    │
│   │ # 秒级回滚到上一版本                                              │    │
│   │ POST /api/v1/routes/{id}/rollback                                │    │
│   │ { "tag": "previous" }                                            │    │
│   │ # 或指定版本                                                      │    │
│   │ { "version": "1.2.0" }                                           │    │
│   └─────────────────────────────────────────────────────────────────┘    │
│                                                                           │
└──────────────────────────────────────────────────────────────────────────┘
```

### 客户端如何使用

```python
from openai import OpenAI

client = OpenAI(
    base_url="http://gateway:8080/v1",
    api_key="sk-air-xxx"
)

# 场景 1：生产代码 - 使用默认版本 (latest)
response = client.chat.completions.create(
    model="finance-bot",  # 自动使用 latest
    messages=[{"role": "user", "content": "..."}]
)

# 场景 2：测试新版本 - 明确指定 tag
response = client.chat.completions.create(
    model="finance-bot:canary",  # 使用灰度版本
    messages=[{"role": "user", "content": "..."}]
)

# 场景 3：保守调用 - 使用经过验证的稳定版本
response = client.chat.completions.create(
    model="finance-bot:stable",  # 使用 stable tag
    messages=[{"role": "user", "content": "..."}]
)
```

### 版本号规范

```
Major.Minor.Patch

Major (破坏性变更):
  • 切换 Provider (openai → anthropic)
  • 模型大版本变化 (gpt-4 → gpt-4o)
  • 删除某个功能

Minor (向后兼容的新功能):
  • 新增 guardrail 规则
  • 调整配额参数
  • 添加 fallback

Patch (Bug 修复):
  • 修复配置错误
  • 调整敏感词列表
  • 优化参数

示例:
  1.0.0 → 1.0.1  修复敏感词遗漏
  1.0.1 → 1.1.0  新增 PII 检测类型
  1.1.0 → 2.0.0  从 GPT-4 切换到 Claude
```

---

## 常见问题

### Q: 为什么不能直接用模型名？

```python
# ❌ 不支持
client.chat.completions.create(model="gpt-4o", ...)

# ✅ 必须使用 Route
client.chat.completions.create(model="my-route", ...)
```

**原因**：

1. **统一管控**：没有 Route，就无法应用配额、安全策略
2. **审计需要**：没有 Route，无法区分"谁"在调用
3. **灵活切换**：硬编码模型名，切换就要改代码

### Q: 一个 Route 可以有多少个 RouteConfig？

理论上无限制。建议：
- 保留 5-10 个历史版本用于回滚
- 同时活跃的标签不超过 5 个（latest, dev, canary, stable, test）

### Q: 修改 RouteConfig 多久生效？

- **配额变更**：立即生效（Redis 原子更新）
- **路由变更**：1-5 秒（L1 缓存 TTL）
- **安全策略**：1-5 秒

### Q: 如何在不影响生产的情况下测试？

```bash
# 1. 创建测试版本
POST /api/v1/routes/{id}/configs
{ "version": "1.3.0-test", "tag": "test", ... }

# 2. 使用专门的测试 tag 调用
model="my-route:test"

# 3. 测试完成后删除测试版本
DELETE /api/v1/routes/{id}/configs/{config_id}
```

---

## 下一步

- [Route Protocol 配置规范](./route-protocol.md) - 完整配置字段参考
- [路由配置详解](../features/gateway/routing.md) - 深入了解多 Provider 路由
- [配额限流](../features/billing/quota.md) - 配额策略详解
- [安全防护](../features/security/guardrails.md) - Guardrails 配置
