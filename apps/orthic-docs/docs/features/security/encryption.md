# 密钥加密

本文档介绍 Orthic 的 Provider API Key 加密存储机制。

## 概述

Provider API Key（如 OpenAI API Key）是高价值敏感信息。Orthic 提供多层加密保护：

- **静态加密**：Key 以加密形式存储在数据库
- **Sidecar 隔离**：解密操作在独立进程中进行
- **内存保护**：明文 Key 使用后立即清零

## 加密架构

```
┌─────────────────┐     ┌─────────────────┐     ┌─────────────────┐
│  Master Key     │────▶│  DEK 加密       │────▶│  Provider Key   │
│  (环境变量/KMS) │     │  (AES-256-GCM)  │     │  (加密存储)     │
└─────────────────┘     └─────────────────┘     └─────────────────┘
```

### 组件说明

| 组件 | 描述 |
|------|------|
| **Master Key** | 32 字节主密钥，用于加密 DEK |
| **DEK** | Data Encryption Key，实际加密数据的密钥 |
| **Encrypted Key** | 加密后的 Provider Key + Nonce |

## 配置加密

### 1. 生成 Master Key

```bash
# 生成 32 字节随机密钥（64 字符 hex）
openssl rand -hex 32
# 输出: a1b2c3d4e5f6...（64 字符）
```

### 2. 配置环境变量

```bash
export MASTER_KEY=a1b2c3d4e5f6...
```

或在配置文件中：

```yaml
encryption:
  key_source: env
  key_env_var: MASTER_KEY
```

### 3. 使用 KMS（推荐生产环境）

```yaml
encryption:
  key_source: aws_kms
  kms:
    key_id: arn:aws:kms:us-east-1:123456789:key/xxx
    region: us-east-1
```

## DEK 策略

DEK 可以按不同粒度生成：

| 策略 | 描述 | 适用场景 |
|------|------|----------|
| `platform` | 整个平台一个 DEK | 单租户部署 |
| `organization` | 每个组织一个 DEK | 多租户 SaaS |
| `provider` | 每个 Provider 一个 DEK | 高安全要求 |

```yaml
encryption:
  dek_strategy: organization
```

## Sidecar 模式

Sidecar 将密钥解密隔离到独立进程，提供更强的安全边界。

### 架构

```
┌─────────────────┐                    ┌─────────────────┐
│     Gateway     │  ──── gRPC ────▶  │    Sidecar      │
│  (无明文密钥)   │                    │  (解密转发)     │
└─────────────────┘                    └─────────────────┘
         │                                      │
         │                                      ▼
         │                              ┌─────────────────┐
         │                              │    Provider     │
         │                              │   (OpenAI等)    │
         └──────────────────────────────┴─────────────────┘
```

### 配置 Sidecar

```yaml
# Gateway 配置
sidecar:
  enabled: true
  address: unix:///var/run/orthic/sidecar.sock
  # 或 TCP
  # address: http://sidecar:9090
```

```yaml
# Sidecar 配置
encryption:
  key_source: env
  key_env_var: MASTER_KEY

server:
  listen: unix:///var/run/orthic/sidecar.sock
```

### 启动 Sidecar

```bash
# Docker
docker run -d \
  -e MASTER_KEY=xxx \
  -v /var/run/orthic:/var/run/orthic \
  orthic/sidecar

# 或直接运行
./decryption-sidecar --config sidecar.yaml
```

## 内存保护

明文密钥使用 `Zeroizing` 包装，确保使用后立即清零：

```rust
use zeroize::Zeroizing;

let api_key: Zeroizing<String> = decrypt_api_key(encrypted);
// 使用 api_key
// 离开作用域时自动清零
```

## 密钥轮换

### Provider Key 轮换

通过 Web Console 轮换 Provider Key：

1. 进入 **Providers** 页面
2. 选择目标 Provider
3. 点击 **更新 API Key**
4. 输入新的 API Key
5. 点击 **保存**

系统会自动使用新的加密密钥重新加密。

### Master Key 轮换

1. 生成新 Master Key
2. 使用迁移工具重新加密所有 DEK
3. 更新环境变量
4. 重启服务

```bash
./orthic-migrate reencrypt-deks \
  --old-key $OLD_MASTER_KEY \
  --new-key $NEW_MASTER_KEY
```

## 安全最佳实践

### 1. Master Key 保护

```bash
# 使用 KMS 而非环境变量
encryption:
  key_source: aws_kms

# 如果使用环境变量，确保：
# - 限制访问权限
# - 不要记录到日志
# - 使用密钥管理工具注入
```

### 2. 启用 Sidecar

```yaml
sidecar:
  enabled: true
```

即使 Gateway 进程被攻破，也无法获取明文 Provider Key。

### 3. 网络隔离

```yaml
# Sidecar 使用 Unix Socket
sidecar:
  address: unix:///var/run/orthic/sidecar.sock

# 或在 K8s 中使用 localhost
sidecar:
  address: http://127.0.0.1:9090
```

### 4. 审计日志

```yaml
encryption:
  audit:
    enabled: true
    log_decryption: true  # 记录解密操作
```

## 故障排查

### 解密失败

```
Error: Failed to decrypt provider key: invalid key
```

检查：
- Master Key 是否正确
- Key 格式是否为 hex
- DEK 是否损坏

### Sidecar 连接失败

```
Error: Failed to connect to sidecar
```

检查：
- Sidecar 进程是否运行
- Socket 文件是否存在
- 权限是否正确

## 下一步

- [API Key 认证](./authentication.md) - 访问控制
- [内容防护](./guardrails.md) - 内容安全
- [部署配置](../../deployment/configuration.md) - 完整配置
