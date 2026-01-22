# API Key 认证

本文档介绍 Orthic Gateway 的 API Key 认证机制。

## 概述

Orthic 使用 API Key 进行身份验证和授权：
- **身份验证**：确认请求者身份
- **授权**：控制可访问的 Route
- **配额隔离**：每个 Key 独立的配额

## API Key 格式

```
sk-air-{workspace_prefix}_{random_string}

示例: sk-air-ws123_xK9mN2pL4qR7sT1u
```

| 部分 | 描述 |
|------|------|
| `sk-air-` | 固定前缀，标识 Orthic Key |
| `ws123` | Workspace 标识 |
| `xK9mN2...` | 随机字符串 |

## 使用 API Key

### HTTP Header

```bash
curl http://gateway/v1/chat/completions \
  -H "Authorization: Bearer sk-air-ws123_xxx" \
  -H "Content-Type: application/json" \
  -d '{...}'
```

### OpenAI SDK

```python
from openai import OpenAI

client = OpenAI(
    api_key="sk-air-ws123_xxx",
    base_url="http://gateway/v1"
)
```

## 创建 API Key

### 通过 Web Console

1. 登录 Web Console
2. 进入 **API Keys** 页面
3. 点击 **创建 API Key**
4. 填写配置：
   - **名称**：便于识别的名称，如 `production-key`
   - **可访问 Route**：选择此 Key 可访问的 Route
   - **过期时间**：设置 Key 的有效期
   - **配额**（可选）：设置独立的 RPM/TPM 限制
5. 点击 **创建**

### 保存 Key

创建成功后，页面会显示完整的 API Key：

```
sk-air-ws123_xK9mN2pL4qR7sT1u
```

> **重要**：完整的 Key 只显示一次，请立即复制并妥善保存。关闭对话框后将无法再次查看。

## Key 属性

| 属性 | 描述 |
|------|------|
| `name` | 显示名称 |
| `route_ids` | 可访问的 Route 列表 |
| `expires_at` | 过期时间 |
| `enabled` | 是否启用 |
| `quota` | 独立配额设置 |
| `metadata` | 自定义元数据 |

## 配额设置

每个 Key 可以设置独立配额：

```json
{
  "quota": {
    "rpm": 100,           // 每分钟请求数
    "tpm": 100000,        // 每分钟 Token 数
    "rpd": 10000,         // 每天请求数
    "tpd": 10000000,      // 每天 Token 数
    "daily_budget": 1000  // 每天预算（美分）
  }
}
```

如果 Key 未设置配额，则使用 Route 的默认配额。

## Key 管理

通过 Web Console 的 **API Keys** 页面管理所有 Key：

### 查看 Key 列表

API Keys 页面显示所有 Key 的：
- 名称和 Key 前缀
- 状态（启用/禁用）
- 可访问的 Route
- 创建时间和过期时间
- 使用量统计

### 编辑 Key

1. 点击 Key 行进入详情页
2. 可修改：名称、可访问 Route、配额设置、启用状态
3. 点击 **保存**

### 撤销 Key

1. 在 Key 列表中找到目标 Key
2. 点击 **撤销** 按钮
3. 确认撤销

撤销后 Key 立即失效，无法恢复。

## Key 轮换

定期轮换 Key 以提高安全性：

1. 进入 Key 详情页
2. 点击 **轮换 Key**
3. 选择轮换方式：
   - **立即轮换**：旧 Key 立即失效
   - **平滑轮换**：设置宽限期，新旧 Key 在宽限期内都可用
4. 复制并保存新 Key

## 安全最佳实践

### 1. Key 存储

```bash
# 使用环境变量
export ORTHIC_API_KEY="sk-air-xxx"

# 使用密钥管理服务
aws secretsmanager get-secret-value --secret-id orthic/api-key
```

**不要**：
- 硬编码在代码中
- 提交到版本控制
- 通过不安全渠道传输

### 2. 最小权限

```json
{
  "route_ids": ["specific_route"],  // 只授权必要的 Route
  "quota": {
    "rpm": 10  // 限制使用量
  }
}
```

### 3. 定期轮换

```bash
# 建议每 90 天轮换一次
0 0 1 */3 * /scripts/rotate-api-keys.sh
```

### 4. 监控异常

```promql
# 监控 Key 使用异常
rate(requests_total{api_key_id="xxx"}[5m]) > 100
```

## 错误响应

### 401 Unauthorized

```json
{
  "error": {
    "code": 1010001,
    "message": "Invalid API key",
    "type": "authentication_error"
  }
}
```

原因：
- Key 格式错误
- Key 不存在
- Key 已撤销

### 403 Forbidden

```json
{
  "error": {
    "code": 1010003,
    "message": "API key does not have access to this route",
    "type": "authorization_error"
  }
}
```

原因：
- Key 无权访问请求的 Route

### Key 过期

```json
{
  "error": {
    "code": 1010002,
    "message": "API key has expired",
    "type": "authentication_error"
  }
}
```

## 下一步

- [密钥加密](./encryption.md) - Provider Key 加密存储
- [内容防护](./guardrails.md) - 请求内容安全
- [配额限流](../billing/quota.md) - 配额配置详解
