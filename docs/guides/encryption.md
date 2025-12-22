# Provider API Key Encryption

本文档介绍如何配置和使用 Provider API Key 加密功能，保护存储在数据库中的 LLM 提供商密钥。

## 概述

Airlock Gateway 使用**信封加密（Envelope Encryption）**架构：

```
Master Key (来自环境变量/AWS KMS/GCP KMS)
    │ 加密
    ▼
DEK (Data Encryption Key，每实例或每组织一个)
    │ 加密
    ▼
Provider API Key (存储在数据库中)
```

## 支持的 Master Key 来源

| 来源 | Feature Flag | 适用场景 | 安全级别 |
|------|--------------|----------|----------|
| `env` | 无需 | 开发/私有部署 | 基础 |
| `aws_kms` | `--features aws-kms` | AWS 生产环境 | 高 |
| `gcp_kms` | `--features gcp-kms` | GCP 生产环境 | 高 |
| `vault` | - | HashiCorp Vault（待实现）| 高 |

## 快速开始

### 1. 环境变量模式（开发环境）

最简单的配置方式，适合开发和私有部署：

```bash
# 生成 32 字节的 Master Key（Base64 编码）
openssl rand -base64 32
# 输出示例: K7gNU3sdo+OL0wNhqoVWhr3g6s1xYv72ol/pe/Unols=

# 设置环境变量
export ENCRYPTION_MASTER_KEY="K7gNU3sdo+OL0wNhqoVWhr3g6s1xYv72ol/pe/Unols="
```

配置文件：

```toml
[encryption]
enabled = true
master_key_source = "env"
master_key_env = "ENCRYPTION_MASTER_KEY"
dek_strategy = "instance"  # 单租户使用 instance，多租户使用 per_organization
```

### 2. AWS KMS 模式（AWS 生产环境）

使用 AWS Key Management Service 管理 Master Key，密钥永不离开 AWS。

#### 编译

```bash
cargo build --release --features aws-kms
```

#### 创建 KMS 密钥

```bash
# 创建对称加密密钥
aws kms create-key \
  --description "Airlock Gateway Master Key" \
  --key-usage ENCRYPT_DECRYPT \
  --key-spec SYMMETRIC_DEFAULT

# 创建别名（可选，便于配置）
aws kms create-alias \
  --alias-name alias/airlock-master-key \
  --target-key-id <key-id>
```

#### 配置认证

AWS SDK 使用标准凭证链：

1. 环境变量 `AWS_ACCESS_KEY_ID` / `AWS_SECRET_ACCESS_KEY`
2. Web Identity Token（EKS/IRSA）
3. ECS 容器凭证
4. EC2 实例元数据
5. 共享凭证文件 `~/.aws/credentials`

推荐在 EKS 中使用 IRSA（IAM Roles for Service Accounts）：

```yaml
# Kubernetes ServiceAccount
apiVersion: v1
kind: ServiceAccount
metadata:
  name: airlock
  annotations:
    eks.amazonaws.com/role-arn: arn:aws:iam::123456789:role/airlock-kms-role
```

#### 配置文件

```toml
[encryption]
enabled = true
master_key_source = "aws_kms"
aws_kms_key_id = "alias/airlock-master-key"  # 或完整 ARN
aws_region = "us-east-1"  # 可选，默认使用 SDK 凭证链
dek_strategy = "per_organization"  # SaaS 多租户推荐
```

#### LocalStack 测试

```toml
[encryption]
enabled = true
master_key_source = "aws_kms"
aws_kms_key_id = "alias/airlock-master-key"
aws_endpoint_url = "http://localhost:4566"  # LocalStack endpoint
```

### 3. GCP Cloud KMS 模式（GCP 生产环境）

使用 Google Cloud Key Management Service 管理 Master Key。

#### 编译

```bash
cargo build --release --features gcp-kms
```

#### 创建 KMS 密钥

```bash
# 创建 KeyRing
gcloud kms keyrings create airlock-ring \
  --location global

# 创建 CryptoKey
gcloud kms keys create master-key \
  --location global \
  --keyring airlock-ring \
  --purpose encryption
```

#### 配置认证

GCP SDK 使用标准凭证链：

1. 环境变量 `GOOGLE_APPLICATION_CREDENTIALS`（服务账号 JSON 文件路径）
2. Application Default Credentials (ADC)
3. GCE/GKE 元数据服务
4. Workload Identity（GKE 推荐）

本地开发：

```bash
# 方式 1：服务账号密钥
export GOOGLE_APPLICATION_CREDENTIALS=/path/to/service-account.json

# 方式 2：ADC（交互式登录）
gcloud auth application-default login
```

GKE Workload Identity：

```yaml
# Kubernetes ServiceAccount
apiVersion: v1
kind: ServiceAccount
metadata:
  name: airlock
  annotations:
    iam.gke.io/gcp-service-account: airlock@my-project.iam.gserviceaccount.com
```

#### 配置文件

```toml
[encryption]
enabled = true
master_key_source = "gcp_kms"
gcp_kms_key_name = "projects/my-project/locations/global/keyRings/airlock-ring/cryptoKeys/master-key"
dek_strategy = "per_organization"
```

## DEK 策略

| 策略 | 描述 | 适用场景 |
|------|------|----------|
| `instance` | 整个实例共享一个 DEK | 单租户、私有部署 |
| `per_organization` | 每个组织独立 DEK | 多租户 SaaS |

`per_organization` 策略提供更强的租户隔离：
- 每个组织的密钥独立，互不影响
- 组织删除时可安全销毁其 DEK
- 支持按组织级别的密钥轮换

## 密钥轮换

### Master Key 轮换

1. 在 KMS 中创建新版本（AWS/GCP KMS 自动处理）
2. 新加密使用新版本，解密自动使用正确版本

### DEK 轮换

```sql
-- 查看当前 DEK 版本
SELECT organization_id, version, created_at, rotated_at
FROM organization_encryption_keys;
```

DEK 轮换流程（自动或手动触发）：
1. 生成新 DEK
2. 重新加密该组织所有 Provider API Key
3. 更新 DEK 版本号

## 安全最佳实践

### 开发环境

```bash
# 使用 .env 文件（不要提交到 Git）
echo "ENCRYPTION_MASTER_KEY=$(openssl rand -base64 32)" >> .env
echo ".env" >> .gitignore
```

### 生产环境

1. **使用云 KMS**：密钥永不离开硬件安全模块
2. **最小权限原则**：只授予 `encrypt` 和 `decrypt` 权限
3. **启用审计日志**：监控密钥使用情况
4. **使用 `per_organization` DEK 策略**：租户隔离

### IAM 策略示例

AWS KMS：

```json
{
  "Version": "2012-10-17",
  "Statement": [{
    "Effect": "Allow",
    "Action": ["kms:Encrypt", "kms:Decrypt", "kms:DescribeKey"],
    "Resource": "arn:aws:kms:us-east-1:123456789:key/xxx"
  }]
}
```

GCP Cloud KMS：

```yaml
# 授予 Cloud KMS CryptoKey Encrypter/Decrypter 角色
gcloud kms keys add-iam-policy-binding master-key \
  --location global \
  --keyring airlock-ring \
  --member serviceAccount:airlock@my-project.iam.gserviceaccount.com \
  --role roles/cloudkms.cryptoKeyEncrypterDecrypter
```

## 故障排查

### 常见错误

| 错误 | 原因 | 解决方案 |
|------|------|----------|
| `master key not found in environment` | 环境变量未设置 | 检查 `ENCRYPTION_MASTER_KEY` |
| `invalid key length` | Master Key 不是 32 字节 | 重新生成 `openssl rand -base64 32` |
| `no AWS credentials found` | AWS 凭证链为空 | 配置 AWS 凭证 |
| `KMS key validation failed` | KMS 密钥不存在或无权限 | 检查密钥名称和 IAM 权限 |
| `GCP credentials not found` | GCP 凭证未配置 | 设置 `GOOGLE_APPLICATION_CREDENTIALS` |

### 调试日志

```bash
RUST_LOG=orthic_storage::encryption=debug ./airlock
```

## 配置参考

完整配置示例：

```toml
[encryption]
# 启用加密
enabled = true

# DEK 策略
dek_strategy = "per_organization"

# Master Key 来源
master_key_source = "aws_kms"  # env | aws_kms | gcp_kms

# 环境变量模式配置
master_key_env = "ENCRYPTION_MASTER_KEY"

# AWS KMS 配置
aws_kms_key_id = "alias/airlock-master-key"
aws_region = "us-east-1"
# aws_endpoint_url = "http://localhost:4566"  # LocalStack

# GCP Cloud KMS 配置
# gcp_kms_key_name = "projects/my-project/locations/global/keyRings/ring/cryptoKeys/key"
```
