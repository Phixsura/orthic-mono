# Orthic 企业私有部署上线保障设计

**日期:** 2026-03-08
**策略:** 稳定性优先（先固后扩）
**目标场景:** 企业私有部署
**目标用户:** 平台/基础设施团队、应用开发者、业务/合规管理者

## 背景

Orthic 是企业 LLM 网关，当前核心 gateway、console API、CI/CD 已相对成熟。为保障上线质量和用户粘性，采用「稳定性优先」策略：先把核心链路做到生产级稳定，Dashboard 做到「专业够用」，部署做到一键化。不追加新功能。

## 竞品环境

全面竞争：LiteLLM Proxy、Portkey/Helicone、AWS Bedrock/Azure AOAI、客户自研方案。

## 核心担忧

1. 稳定性/可靠性
2. 用户体验粗糙
3. 部署复杂度

---

## Section 1: 测试加固

### P0 — 阻塞上线

| 模块 | 风险 | 现状 |
|---|---|---|
| QuotaHandler | 限速失效 = 无限免费请求或误杀付费用户 | 零测试 |
| CreditHandler + BillingStore | 计费错误 = 收入损失 | 零测试 |
| GatewayCache hit/miss 路径 | 缓存穿透 = DB 雪崩 | 仅测了消息序列化 |
| ProviderKeyHandler | 多 Key 轮转失败 = 所有请求 503 | 零测试 |

### P1 — 强烈建议

| 模块 | 风险 | 现状 |
|---|---|---|
| EncryptionService 全链路 | DEK 轮转后无法解密 = Provider Key 丢失 | 零集成测试 |
| Console API 正向路径 | CRUD 操作出错只能靠用户发现 | 仅有 401 测试 |
| SensitiveWordFilter | 敏感词过滤失效 | 零测试 |
| LiabilityHandler | 免责声明注入逻辑 | 零测试 |

### P2 — 上线后迭代

- E2E 全链路测试（auth→quota→billing→forward→log）
- Load test 扩展（SSE streaming、failover、quota exhaustion）
- 前端组件测试

### 策略

- P0: 为每个 handler 抽取可 mock 的 trait（解决 Store 神对象对测试的阻塞），编写单元测试
- P1: 编写集成测试（需 DB fixture）
- 不追求覆盖率数字，只覆盖关键决策路径

---

## Section 2: Dashboard 打磨

### P0 — 阻塞上线（数据不真实 = 信任崩塌）

| 问题 | 位置 | 影响 |
|---|---|---|
| Metrics 图表使用 Math.random() | ErrorsTab, KeysTab, RoutesTab, ProvidersTab | 趋势火花图、变化百分比每次渲染随机跳动 |
| P90/P95/P99 延迟伪造 | OverviewTab | 用 avg x 固定系数伪造延迟百分位，误导客户 |
| MFA 验证是空壳 | Settings-Security | verifyMfaMutation 返回 Promise.resolve()，任意代码通过 |
| 硬编码 Asia/Shanghai + zh-CN | 所有 Metrics Tab | 国际客户看到中文日期和错误时区 |

**修复方案:**
- Math.random() / 伪造数据: 移除这些图表/数据点，用「暂无数据」或不显示。宁可少展示，不能展示假数据
- MFA 验证: 对接真实后端 API，或隐藏 MFA 功能入口
- 硬编码时区/语言: 使用浏览器 locale 和用户时区

### P1 — 上线前应修复

| 问题 | 位置 |
|---|---|
| Theme 不持久化 | Settings-Appearance |
| ApiKeyEdit 缺少 RPD/TPD 和过期字段 | ApiKeyEdit |
| AuditLog 无详情、操作者仅截断 ID | AuditLog |
| Webhooks/Alerts 绕过类型安全管线 | Webhooks, Alerts |
| Route 名称无校验 | Routes list |
| Webhooks 错误静默吞掉 | Webhooks |

### P2 — 上线后迭代

- Login 移除硬编码演示凭据
- Settings 会话管理 "Coming Soon" 实现或移除
- Playground API Key 体验优化

---

## Section 3: 部署简化

### P0 — 阻塞上线

| 问题 | 修复 |
|---|---|
| Redis 默认无密码 | Helm `auth.enabled: true`，自动生成密码存入 Secret |
| Helm 探针路径错误（liveness/readiness 都用 /health） | liveness → /health/live，readiness → /health/ready |
| Dockerfile.console 缺少 curl | 运行时镜像加入 curl |
| migration Job 引用未定义 values | 修复 .Values.postgresql.host 引用 |

### P1 — 上线前应修复

| 问题 | 修复 |
|---|---|
| 无 HPA 模板 | 添加 HPA（gated behind .Values.autoscaling.enabled） |
| 无 PDB 模板 | 添加 PDB |
| Ingress TLS 默认关闭 | values-full.yaml 中默认开启 |
| 文档全部中文 | 优先翻译 quickstart 和 Kubernetes 部署文档 |
| config.yaml ${VAR} 替换可能不生效 | 验证并修复或更新文档 |

### P2 — 上线后迭代

- 自动备份 CronJob
- cert-manager 集成示例
- config migrate 命令实现
- CHANGELOG.md

---

## Section 4: 可观测性验证

一次性上线前冒烟测试，不写新代码，只验证并记录结果。

### 验证项

| 验证项 | 方法 |
|---|---|
| Gateway metrics 在真实负载下准确 | k6 load test → 对比 Prometheus 查询 |
| 错误场景 metrics 正确打点 | 构造 401/429/500 请求，验证 metrics label |
| Trace 链路完整 | 一次完整请求后查看 trace，确认所有 handler span |
| Cache 失效 Pub/Sub 工作 | Console API 改 route quota → 观察 gateway 日志 |
| 日志格式满足 ELK/Loki 采集 | 确认 JSON 格式，包含 logid、trace_id |

### 执行方式

1. docker-compose 起完整环境
2. k6 + curl 构造正常/异常请求
3. 查询 Prometheus 端点
4. 检查日志格式
5. 验证 cache invalidation
6. 记录 checklist（通过/不通过），不通过的归入修复任务

---

## 优先级总览

```
阻塞上线 (P0):
├── 测试: QuotaHandler, CreditHandler, GatewayCache, ProviderKeyHandler
├── Dashboard: 移除 Math.random() 假数据, 修复 MFA 空壳, 移除硬编码时区
└── 部署: Redis 密码, 探针路径, Console Dockerfile, migration Job

上线前修复 (P1):
├── 测试: EncryptionService, Console API 正向, SensitiveWordFilter, LiabilityHandler
├── Dashboard: Theme 持久化, ApiKeyEdit 字段, AuditLog 详情, 类型安全迁移
└── 部署: HPA, PDB, TLS 默认开, 英文文档

上线后迭代 (P2):
├── 测试: E2E, Load test 扩展, 前端组件测试
├── Dashboard: 演示凭据, 会话管理, Playground 体验
└── 部署: 备份 CronJob, cert-manager, config migrate, CHANGELOG
```

---

## 成功标准

- P0 全部完成，无已知假数据或安全空壳
- P1 完成 80% 以上
- 可观测性验证 checklist 全部通过
- 新客户能在 30 分钟内完成首次 Helm 部署并发出第一个 LLM 请求
