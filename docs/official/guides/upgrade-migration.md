# 升级与迁移指南

本指南帮助您安全地升级 Orthic Gateway 版本和迁移配置。

---

## 版本策略

Orthic 遵循语义化版本规范：

```
MAJOR.MINOR.PATCH
  │     │     │
  │     │     └── 向后兼容的 Bug 修复
  │     └──────── 向后兼容的新功能
  └────────────── 可能包含破坏性变更
```

### 版本支持周期

| 版本类型 | 支持期限 | 说明 |
|----------|----------|------|
| 当前主版本 | 活跃开发 | 接收所有更新 |
| 上一主版本 | 12 个月 | 仅安全更新 |
| 更早版本 | 不支持 | 建议升级 |

---

## 升级前准备

### 1. 检查兼容性

查看目标版本的变更日志：

```bash
# 查看 CHANGELOG
cat CHANGELOG.md

# 或访问发布页面
# https://github.com/your-org/orthic/releases
```

关注以下内容：
- **Breaking Changes**: 破坏性变更
- **Deprecated**: 即将废弃的功能
- **Migration Required**: 需要迁移的配置

### 2. 备份数据

```bash
# 备份数据库
pg_dump -h localhost -U orthic -d orthic -F c -f orthic_backup_$(date +%Y%m%d).dump

# 导出配置
curl http://console:8081/api/v1/export > config_backup_$(date +%Y%m%d).json
```

### 3. 测试环境验证

1. 在测试环境部署新版本
2. 运行集成测试
3. 验证关键功能
4. 检查监控指标

---

## 滚动升级流程

### Kubernetes 升级

**推荐方式：滚动更新**

```bash
# 1. 更新镜像版本
kubectl set image deployment/orthic-gateway \
  gateway=orthic/gateway:v1.2.0

# 2. 监控升级进度
kubectl rollout status deployment/orthic-gateway

# 3. 如遇问题，回滚
kubectl rollout undo deployment/orthic-gateway
```

**Helm 升级**：

```bash
# 1. 更新 values.yaml 中的版本
# image:
#   tag: v1.2.0

# 2. 执行升级
helm upgrade orthic ./deploy/helm/orthic \
  --namespace orthic \
  --values values.yaml

# 3. 回滚
helm rollback orthic 1  # 回滚到版本 1
```

### Docker Compose 升级

```bash
# 1. 更新 docker-compose.yaml 中的镜像版本
# image: orthic/gateway:v1.2.0

# 2. 拉取新镜像
docker-compose pull

# 3. 滚动更新（零停机）
docker-compose up -d --no-deps --scale gateway=2 gateway
docker-compose up -d --no-deps --scale gateway=1 gateway
```

### 手动升级

```bash
# 1. 停止旧实例
systemctl stop orthic-gateway

# 2. 备份旧版本
mv /usr/local/bin/orthic-gateway /usr/local/bin/orthic-gateway.bak

# 3. 安装新版本
cp orthic-gateway-v1.2.0 /usr/local/bin/orthic-gateway
chmod +x /usr/local/bin/orthic-gateway

# 4. 启动新实例
systemctl start orthic-gateway

# 5. 验证
curl http://localhost:8080/health
```

---

## 数据库迁移

### 自动迁移

Gateway 启动时自动检测并执行必要的数据库迁移：

```
Starting Orthic Gateway v1.2.0
Checking database migrations...
Applying migration: 20240115_add_quota_columns
Applying migration: 20240120_add_audit_index
Migrations completed successfully
```

### 手动迁移

如需手动控制迁移：

```bash
# 查看待执行的迁移
orthic-gateway migrate --status

# 执行迁移
orthic-gateway migrate --up

# 回滚迁移（谨慎使用）
orthic-gateway migrate --down 1
```

### 迁移失败处理

```bash
# 1. 查看迁移错误
orthic-gateway migrate --status

# 2. 检查数据库状态
psql $DATABASE_URL -c "SELECT * FROM _orthic_migrations ORDER BY id DESC LIMIT 5"

# 3. 手动修复后重试
psql $DATABASE_URL -f fix_migration.sql
orthic-gateway migrate --up
```

---

## 配置迁移

### 配置格式变更

不同版本可能调整配置格式。以下是常见迁移示例：

#### v1.0 → v1.1: 缓存配置重构

**旧格式 (v1.0)**：
```yaml
cache:
  local_max_capacity: 10000
  local_ttl: 300
  redis_ttl: 3600
```

**新格式 (v1.1)**：
```yaml
cache:
  l1:
    max_capacity: 10000
    ttl_seconds: 300
  l2:
    enabled: true
    ttl_seconds: 3600
```

#### v1.1 → v1.2: Guardrails 配置重构

**旧格式 (v1.1)**：
```yaml
pii_detection: true
pii_action: redact
injection_detection: true
```

**新格式 (v1.2)**：
```yaml
guardrails:
  input:
    pii:
      enabled: true
      action: redact
    injection:
      enabled: true
      action: block
```

### 配置迁移工具

```bash
# 使用迁移工具转换配置
orthic-gateway config migrate \
  --from v1.0 \
  --to v1.2 \
  --input old-config.yaml \
  --output new-config.yaml

# 验证新配置
orthic-gateway config validate --config new-config.yaml
```

---

## 主要版本升级

### v0.x → v1.0

**破坏性变更**：

1. **API Key 格式变更**
   - 旧格式: `ak_xxx`
   - 新格式: `sk-air-xxx`
   - 迁移: 旧 Key 仍可使用，但建议更新

2. **错误码体系重构**
   - 采用 7 位错误码系统
   - 迁移: 更新客户端错误处理逻辑

3. **配置结构调整**
   - 使用迁移工具转换

**迁移步骤**：

```bash
# 1. 备份
pg_dump ... > backup.dump

# 2. 升级数据库 Schema
orthic-gateway migrate --up

# 3. 迁移配置
orthic-gateway config migrate --from v0.9 --to v1.0 ...

# 4. 部署新版本
kubectl set image deployment/orthic-gateway gateway=orthic/gateway:v1.0.0

# 5. 验证
curl http://gateway:8080/health
```

### v1.x → v2.0 (未来)

计划中的主要变更：

- 多租户增强
- 新的 Pipeline 架构
- API 版本升级

详细迁移指南将随版本发布。

---

## 回滚流程

### 快速回滚

```bash
# Kubernetes
kubectl rollout undo deployment/orthic-gateway

# Helm
helm rollback orthic

# Docker Compose
docker-compose up -d --force-recreate gateway
# 确保 docker-compose.yaml 中是旧版本
```

### 数据库回滚

**注意**：数据库回滚可能导致数据丢失，仅在必要时执行。

```bash
# 1. 停止所有 Gateway 实例
kubectl scale deployment/orthic-gateway --replicas=0

# 2. 从备份恢复数据库
pg_restore -h localhost -U orthic -d orthic -c orthic_backup.dump

# 3. 部署旧版本
kubectl set image deployment/orthic-gateway gateway=orthic/gateway:v1.1.0

# 4. 恢复实例数
kubectl scale deployment/orthic-gateway --replicas=3
```

---

## 从竞品迁移

### 从 LiteLLM 迁移

**API 兼容**：Orthic 兼容 OpenAI API 格式，大多数客户端无需修改。

**主要变更**：
1. 更新 API 端点 URL
2. 创建 Orthic API Key
3. 配置对应的 Route

```python
# 修改前
client = OpenAI(
    base_url="http://litellm:8000/v1",
    api_key="sk-xxx"
)

# 修改后
client = OpenAI(
    base_url="http://orthic-gateway:8080/v1",
    api_key="sk-air-xxx"  # Orthic API Key
)
```

### 从自建代理迁移

1. **配置 Provider**
   - 在 Console 中添加 LLM Provider
   - 配置 API Key

2. **创建 Route**
   - 设置路由规则
   - 配置配额和 Guardrails

3. **生成 API Key**
   - 为每个客户端创建 Key
   - 分配到对应 Route

4. **切换流量**
   - 更新客户端配置
   - 逐步切换（灰度）

---

## 升级检查清单

### 升级前

- [ ] 阅读目标版本的 CHANGELOG
- [ ] 备份数据库
- [ ] 导出配置
- [ ] 在测试环境验证
- [ ] 准备回滚方案
- [ ] 通知相关团队

### 升级中

- [ ] 执行滚动更新
- [ ] 监控健康检查
- [ ] 观察错误率
- [ ] 检查关键指标

### 升级后

- [ ] 验证功能正常
- [ ] 检查日志无异常
- [ ] 确认监控告警正常
- [ ] 更新运维文档
- [ ] 清理备份（保留合理期限）

---

## 下一步

- [配置参考](../deployment/configuration.md) - 最新配置说明
- [变更日志](../changelog.md) - 版本历史
- [故障排查](./troubleshooting.md) - 升级问题诊断
