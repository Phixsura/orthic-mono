# 用量统计

本文档介绍 Orthic Gateway 的用量统计和计费功能。

## 概述

用量统计帮助你：
- 追踪 Token 和成本消耗
- 分析使用模式
- 优化 LLM 支出
- 生成账单报告

## 统计维度

### 时间维度

| 维度 | 描述 | 用途 |
|------|------|------|
| 实时 | 每分钟更新 | 监控告警 |
| 小时 | 按小时聚合 | 趋势分析 |
| 日 | 按日聚合 | 日报 |
| 月 | 按月聚合 | 月度账单 |

### 分组维度

| 维度 | 描述 |
|------|------|
| `workspace` | 按工作空间 |
| `route` | 按路由 |
| `api_key` | 按 API Key |
| `provider` | 按 Provider |
| `model` | 按模型 |

## 成本计算

### Token 定价

成本按模型定价计算：

```
成本 = (input_tokens × input_price) + (output_tokens × output_price)
```

内置定价表（可自定义）：

| 模型 | 输入 ($/1M) | 输出 ($/1M) |
|------|-------------|-------------|
| gpt-4o | $2.50 | $10.00 |
| gpt-4o-mini | $0.15 | $0.60 |
| claude-3-opus | $15.00 | $75.00 |
| claude-3-sonnet | $3.00 | $15.00 |
| claude-3-haiku | $0.25 | $1.25 |

### 自定义定价

```yaml
pricing:
  custom:
    - provider: openai
      model: gpt-4o
      input_price_per_million: 2.50
      output_price_per_million: 10.00
    - provider: anthropic
      model: claude-3-opus
      input_price_per_million: 15.00
      output_price_per_million: 75.00
```

## 信用额度

### 预付费模式

```yaml
billing:
  mode: prepaid
  credit_balance: 100000  # $1000 信用额度（美分）
```

工作流程：
1. 管理员充值信用额度
2. 每次请求扣减成本
3. 余额不足时拒绝请求 (402)

### 后付费模式

```yaml
billing:
  mode: postpaid
  monthly_limit_cents: 100000  # $1000/月限额
```

工作流程：
1. 记录用量
2. 月末生成账单
3. 超出限额时告警或阻止

## 查询用量

### 通过 Web Console

1. 登录 Web Console
2. 进入 **Usage** 页面
3. 选择时间范围

### 汇总统计

页面顶部显示选定时间段的汇总数据：

| 指标 | 示例值 |
|------|--------|
| 总请求数 | 125,000 |
| 总输入 Token | 15,000,000 |
| 总输出 Token | 8,000,000 |
| 总成本 | $450.00 |
| 成功率 | 99.5% |

### 按维度统计

切换不同的统计维度：

- **按 Route**：查看各 Route 的用量分布
- **按模型**：查看各模型的用量分布
- **按日期**：查看每日用量变化

### 趋势图表

页面提供交互式图表，支持：
- 选择指标（请求数/Token 数/成本）
- 选择时间粒度（小时/天/周）
- 拖拽缩放时间范围

## 报告导出

通过 **Usage** 页面导出报告：

1. 设置时间范围和筛选条件
2. 点击 **导出** 按钮
3. 选择格式：
   - **CSV**：原始数据，便于进一步分析
   - **PDF**：格式化报告，适合分享

## Dashboard 展示

### Overview 面板

```
┌─────────────────────────────────────────────────────────────────┐
│ Total Requests      Token Usage       Cost Today    Credit Left │
│ 12,500 (+15%)       2.5M tokens       $45.00        $955.00     │
└─────────────────────────────────────────────────────────────────┘
```

### 成本趋势图

```
Cost Trend (Last 30 Days)
$60 ┤                          ╭─╮
$40 ┤      ╭─╮    ╭──╮    ╭───╯ │
$20 ┤──────╯ ╰────╯  ╰────╯     ╰───
$0  ┴────────────────────────────────
    Jan 1                        Jan 30
```

### 按模型分布

```
Model Distribution (Tokens)
┌──────────────────────────────────────┐
│ gpt-4o       ████████████████  60%   │
│ gpt-4o-mini  ████████         30%    │
│ claude-3     ███              10%    │
└──────────────────────────────────────┘
```

## 告警配置

### 成本告警

```yaml
alerts:
  - name: daily_cost_high
    condition: daily_cost_cents > 5000  # $50/天
    action: notify
    channels:
      - slack
      - email

  - name: monthly_budget_warning
    condition: monthly_cost_cents > 80000  # 80% of $1000
    action: notify

  - name: credit_low
    condition: credit_balance < 10000  # < $100
    action: notify
```

### 异常检测

```yaml
alerts:
  - name: cost_spike
    condition: hourly_cost > 3x_average  # 小时成本超过平均 3 倍
    action: notify

  - name: unusual_model
    condition: new_model_detected
    action: log
```

## 成本优化

### 1. 模型选择优化

根据任务选择合适模型：

| 任务类型 | 推荐模型 | 成本 |
|----------|----------|------|
| 简单问答 | gpt-4o-mini | 低 |
| 复杂推理 | gpt-4o | 中 |
| 创作写作 | claude-3-opus | 高 |

### 2. 缓存优化

```yaml
cache:
  enabled: true
  ttl_seconds: 3600
  match_fields:
    - model
    - messages
```

缓存命中节省 100% 成本。

### 3. Token 优化

```yaml
transform:
  request:
    # 精简系统提示
    system_prompt: "You are a helpful assistant."  # 而非冗长说明

  response:
    # 限制输出长度
    max_tokens: 500  # 按需设置
```

### 4. 批量处理

```yaml
# 开启批量 API
batch:
  enabled: true
  discount: 0.5  # 50% 折扣
```

## 数据保留

### 保留策略

```yaml
usage:
  retention:
    realtime: 7d      # 实时数据保留 7 天
    hourly: 90d       # 小时数据保留 90 天
    daily: 2y         # 日数据保留 2 年
    monthly: forever  # 月数据永久保留
```

### 数据聚合

```
实时数据 → (7天后) → 聚合为小时数据
小时数据 → (90天后) → 聚合为日数据
日数据 → (2年后) → 聚合为月数据
```

## 下一步

- [配额限流](./quota.md) - 限流配置
- [审计日志](../observability/logging.md) - 详细日志
- [监控指标](../observability/metrics.md) - Prometheus 指标
