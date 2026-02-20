# 更新日志

本文档记录 Orthic Gateway 的版本更新历史。

## 版本号规则

遵循 [语义化版本](https://semver.org/)：

- **主版本号**：不兼容的 API 变更
- **次版本号**：向下兼容的功能新增
- **修订号**：向下兼容的问题修复

## [Unreleased]

### 计划中
- 支持更多 LLM Provider（Google Gemini、Mistral）
- 批量 API 支持
- 高级缓存策略

---

## [1.0.0] - 2024-01-15

### 新增
- **Gateway 核心功能**
  - OpenAI 兼容 API 代理
  - 多 Provider 支持（OpenAI、Anthropic、Azure）
  - 流式响应（SSE）支持
  - 请求签名验证（HMAC-SHA256）

- **认证与授权**
  - API Key 管理
  - Route 和 RouteConfig 版本管理
  - 按 Route/API Key 的权限控制

- **配额与计费**
  - RPM/TPM/RPD/TPD 配额限制
  - Token 计数与成本计算
  - 信用额度管理

- **安全防护**
  - PII 检测与脱敏
  - 提示注入检测
  - 敏感词过滤
  - Provider Key 加密存储

- **可观测性**
  - Prometheus 指标导出
  - OpenTelemetry 追踪
  - 审计日志

- **部署**
  - Docker 镜像
  - Helm Chart
  - Docker Compose 配置

### 文档
- 快速开始指南
- API 参考
- 部署指南
- 配置参考

---

## [0.9.0] - 2024-01-01 (Beta)

### 新增
- 基础代理功能
- PostgreSQL 存储
- Redis 缓存

### 修复
- 流式响应内存泄漏
- 高并发下的连接池问题

---

## 升级指南

### 从 0.9.x 升级到 1.0.0

1. **数据库迁移**
   ```bash
   orthic migrate --to 1.0.0
   ```

2. **配置变更**
   - `quota.rate_limit` 重命名为 `quota.rpm`
   - `logging.audit_level` 移至 `logging.audit.level`

3. **API 变更**
   - `/api/v1/keys` 重命名为 `/api/v1/api-keys`
   - 错误响应格式统一

### 兼容性矩阵

| Orthic 版本 | PostgreSQL | Redis | Kubernetes |
|-------------|------------|-------|------------|
| 1.0.x | 14+ | 6+ | 1.24+ |
| 0.9.x | 13+ | 6+ | 1.22+ |

---

## 贡献者

感谢所有为 Orthic 做出贡献的开发者！

---

## 获取帮助

如有问题，请联系内部技术支持团队。
