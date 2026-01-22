# 支持的 Providers

Orthic Gateway 支持主流 LLM 提供商，通过统一的 OpenAI 兼容 API 访问所有模型。

---

## Provider 列表

### OpenAI

| 字段 | 值 |
|------|-----|
| 类型 | `openai` |
| 默认 Base URL | `https://api.openai.com/v1` |
| 认证方式 | Bearer Token |

**支持的模型**：

| 模型 | 类型 | 上下文窗口 |
|------|------|------------|
| `gpt-4o` | Chat | 128K |
| `gpt-4o-mini` | Chat | 128K |
| `gpt-4-turbo` | Chat | 128K |
| `gpt-4` | Chat | 8K |
| `gpt-3.5-turbo` | Chat | 16K |
| `text-embedding-3-small` | Embedding | 8K |
| `text-embedding-3-large` | Embedding | 8K |

**配置示例**：

```yaml
provider:
  name: openai-prod
  type: openai
  base_url: https://api.openai.com/v1
  # API Key 通过 Console 安全配置
```

---

### Anthropic

| 字段 | 值 |
|------|-----|
| 类型 | `anthropic` |
| 默认 Base URL | `https://api.anthropic.com` |
| 认证方式 | x-api-key Header |

**支持的模型**：

| 模型 | 类型 | 上下文窗口 |
|------|------|------------|
| `claude-3-5-sonnet-20241022` | Chat | 200K |
| `claude-3-opus-20240229` | Chat | 200K |
| `claude-3-sonnet-20240229` | Chat | 200K |
| `claude-3-haiku-20240307` | Chat | 200K |

**配置示例**：

```yaml
provider:
  name: anthropic-prod
  type: anthropic
  base_url: https://api.anthropic.com
```

**注意事项**：
- Anthropic API 格式与 OpenAI 不同，Gateway 会自动转换
- `system` 消息会被转换为 Anthropic 的 system 参数

---

### Azure OpenAI

| 字段 | 值 |
|------|-----|
| 类型 | `azure_openai` |
| Base URL 格式 | `https://{resource}.openai.azure.com` |
| 认证方式 | api-key Header |

**支持的模型**：
- 取决于你在 Azure 部署的模型

**配置示例**：

```yaml
provider:
  name: azure-eastus
  type: azure_openai
  base_url: https://my-resource.openai.azure.com
  # 需要配置 deployment_id
```

**特殊配置**：

| 参数 | 说明 |
|------|------|
| `deployment_id` | Azure 部署名称 |
| `api_version` | API 版本，如 `2024-02-15-preview` |

---

### DeepSeek

| 字段 | 值 |
|------|-----|
| 类型 | `deepseek` |
| 默认 Base URL | `https://api.deepseek.com` |
| 认证方式 | Bearer Token |

**支持的模型**：

| 模型 | 类型 | 说明 |
|------|------|------|
| `deepseek-chat` | Chat | 通用对话 |
| `deepseek-coder` | Chat | 代码生成 |
| `deepseek-reasoner` | Chat | 推理增强 |

**配置示例**：

```yaml
provider:
  name: deepseek-prod
  type: deepseek
  base_url: https://api.deepseek.com
```

---

### 智谱 AI (Zhipu)

| 字段 | 值 |
|------|-----|
| 类型 | `zhipu` |
| 默认 Base URL | `https://open.bigmodel.cn/api/paas/v4` |
| 认证方式 | Bearer Token |

**支持的模型**：

| 模型 | 类型 | 说明 |
|------|------|------|
| `glm-4` | Chat | 高性能模型 |
| `glm-4-flash` | Chat | 快速响应 |
| `glm-3-turbo` | Chat | 性价比高 |
| `embedding-2` | Embedding | 文本嵌入 |

**配置示例**：

```yaml
provider:
  name: zhipu-prod
  type: zhipu
  base_url: https://open.bigmodel.cn/api/paas/v4
```

---

### Moonshot (月之暗面)

| 字段 | 值 |
|------|-----|
| 类型 | `moonshot` |
| 默认 Base URL | `https://api.moonshot.cn/v1` |
| 认证方式 | Bearer Token |

**支持的模型**：

| 模型 | 类型 | 上下文窗口 |
|------|------|------------|
| `moonshot-v1-8k` | Chat | 8K |
| `moonshot-v1-32k` | Chat | 32K |
| `moonshot-v1-128k` | Chat | 128K |

**配置示例**：

```yaml
provider:
  name: moonshot-prod
  type: moonshot
  base_url: https://api.moonshot.cn/v1
```

---

### Ollama (本地部署)

| 字段 | 值 |
|------|-----|
| 类型 | `ollama` |
| 默认 Base URL | `http://localhost:11434/v1` |
| 认证方式 | 无 |

**支持的模型**：
- 取决于本地安装的模型

**常用模型**：

| 模型 | 说明 |
|------|------|
| `llama3:8b` | Llama 3 8B |
| `llama3:70b` | Llama 3 70B |
| `mistral` | Mistral 7B |
| `qwen2:7b` | Qwen 2 7B |
| `codellama` | 代码生成 |

**配置示例**：

```yaml
provider:
  name: ollama-local
  type: ollama
  base_url: http://localhost:11434/v1
```

**注意事项**：
- Ollama 需要先在本地安装并运行
- 确保 Gateway 能够访问 Ollama 服务地址

---

### 通用 OpenAI 兼容

对于其他 OpenAI 兼容的 API（如 vLLM、LocalAI、LM Studio），使用 `openai` 类型：

```yaml
provider:
  name: vllm-local
  type: openai
  base_url: http://vllm-server:8000/v1
```

---

## 通过 Console 添加 Provider

1. 登录 Dashboard，进入 **Providers** 页面
2. 点击 **添加 Provider**
3. 填写配置：
   - **名称**：唯一标识，如 `openai-prod`
   - **类型**：选择 Provider 类型
   - **Base URL**：API 地址（可选，使用默认值）
   - **API Key**：Provider 的 API 密钥
4. 点击 **创建**

> **安全说明**：API Key 使用 AES-256-GCM 加密存储，Gateway 进程不接触明文密钥。详见 [Sidecar 架构](../concepts/sidecar.md)。

---

## 多 Provider 高可用配置

配置多个 Provider 实现故障转移：

```yaml
routing:
  provider: openai-prod
  model: gpt-4o

  fallback:
    - provider: azure-eastus
      model: gpt-4
    - provider: anthropic-prod
      model: claude-3-5-sonnet-20241022
```

当主 Provider 失败时，自动切换到备用 Provider。

➡️ [详细配置指南](../guides/multi-provider.md)

---

## 下一步

- [路由配置](../features/gateway/routing.md) - 配置 Route 使用 Provider
- [多 Provider 配置](../guides/multi-provider.md) - 高可用配置指南
- [负载均衡](../features/gateway/load-balancing.md) - 多 Key 轮换
