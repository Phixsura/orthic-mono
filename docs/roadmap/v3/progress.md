# Orthic Gateway v3 Detailed Progress

> 按路线图模块的详细实现进度

---

## 开发规范

### Claude Code 开发指引

在使用 Claude Code 开发功能时，**必须按照当前 Phase 和 Milestone 在 `docs/roadmap/v3/` 下建立对应文件夹**，记录设计文档和实现进度。

**目录结构：**

```
docs/roadmap/v3/
├── README.md           # 总览
├── progress.md         # 本文件 - 详细进度
├── next-steps.md       # 下一步计划
├── changelog.md        # 变更日志
│
├── phase1/             # Phase 1: Foundation
│   ├── README.md       # Phase 1 概述
│   ├── m1.1-gateway/   # Milestone 1.1: 基础网关
│   │   ├── design.md   # 设计文档
│   │   └── progress.md # 实现进度
│   ├── m1.2-input-shield/
│   ├── m1.3-cost-control/
│   └── ...
│
├── phase2/             # Phase 2: Risk Shield
│   ├── README.md
│   ├── m2.1-output-shield/
│   ├── m2.2-policy-engine/
│   └── m2.3-cost-breaker/
│
└── ...
```

**开发流程：**

1. **开始新功能前**
   - 确认当前在哪个 Phase/Milestone
   - 在对应目录下创建 `design.md` 说明设计方案
   - 更新本文件 (`progress.md`) 的对应模块状态

2. **开发过程中**
   - 在目录下的 `progress.md` 记录实现进度
   - 遇到重大决策记录在 `design.md`

3. **完成功能后**
   - 更新状态为 ✅
   - 在 `changelog.md` 添加变更记录
   - 提交代码时关联对应 Milestone

**示例：开发 Liability Detector**

```bash
# 1. 创建目录
mkdir -p docs/roadmap/v3/phase2/m2.1-output-shield/liability-detector

# 2. 创建设计文档
cat > docs/roadmap/v3/phase2/m2.1-output-shield/liability-detector/design.md << 'EOF'
# Liability Detector 设计

## 概述
检测 AI 输出中可能产生法律责任的内容。

## 承诺类型
- 价格保证
- 服务承诺
- ...

## 接口设计
...
EOF

# 3. 更新 progress.md 状态为 🔸 进行中
# 4. 开发完成后更新为 ✅ 并记录 changelog
```

---

## Phase 1: Foundation (基础版)

**目标周期：** 6 周
**当前进度：** 40%
**状态：** 🔸 进行中

### Milestone 1.1: 基础网关 🔸 进行中

| 功能 | 验收标准 | 状态 | 实现位置 |
|------|----------|------|----------|
| OpenAI 兼容 API | SDK 无需修改 | ✅ | `orthic-core/src/server/` |
| 多 Provider 路由 | OpenAI/Anthropic/Azure | ✅ | `orthic-providers/` |
| 流式响应 | 延迟 < 50ms | ✅ | `orthic-core/src/server/stream.rs` |
| 基础认证 | 无效 Key 返回 401 | ✅ | `orthic-gateway/src/auth/` |
| 请求日志 | 可查询 7 天 | 🔸 | `orthic-gateway/src/audit/` |

**请求日志差距分析：**

| 子功能 | 状态 | 说明 |
|--------|------|------|
| 日志写入 | ✅ | 支持 stdout/file/database 输出 |
| 日志格式 | ✅ | 包含请求/响应/成本/风险信息 |
| 保留策略 | ❌ | 未实现 7 天自动清理 |
| **查询 API** | ❌ | 无 HTTP API 接口 |

**待完成任务：**

1. **添加请求日志查询 API** (P1)
   ```
   GET /api/v1/logs
     ?start_time=2024-01-01T00:00:00Z
     &end_time=2024-01-02T00:00:00Z
     &api_key_id=xxx
     &model=gpt-4
     &risk_level=high
     &limit=100

   GET /api/v1/logs/{log_id}
   ```

2. **实现保留策略** (P2)
   - 定时任务清理过期日志
   - 可配置保留天数 (默认 7 天)

### Milestone 1.2: 输入防护 🔸 进行中

| 功能 | 验收标准 | 状态 | 实现位置 | 差距 |
|------|----------|------|----------|------|
| PII 检测 | 12+ 类型，准确率 > 95% | ❌ | `filter/pii.rs` | 仅支持 Email + 手机 |
| 机密检测 | AWS/GCP/JWT 等 | 🔸 | `filter/sensitive.rs` | 需扩展模式 |
| 注入检测 | 准确率 > 90% | ❌ | `filter/injection.rs` | 仅 10 个硬编码模式 |
| PII 脱敏 | 可逆/不可逆两种模式 | ❌ | - | 未实现 |
| 风险阻断 | 可配置拦截策略 | 🔸 | `handlers/filter.rs` | 基础实现 |

**待完成任务：**

1. **PII 检测扩展** (优先级: P0)
   ```
   需要支持的类型：
   - [x] 电子邮箱
   - [x] 电话号码 (中国)
   - [ ] 电话号码 (国际格式)
   - [ ] 身份证号 (中国)
   - [ ] SSN (美国)
   - [ ] 护照号码
   - [ ] 信用卡号
   - [ ] 银行账号
   - [ ] IP 地址
   - [ ] 物理地址
   - [ ] 医疗记录号
   ```

2. **注入检测增强** (优先级: P0)
   ```
   当前: 硬编码关键词匹配
   目标:
   - 更多注入模式 (100+)
   - 上下文感知检测
   - 可配置规则引擎
   ```

3. **PII 脱敏实现** (优先级: P1)
   ```
   需要实现:
   - 不可逆脱敏: [EMAIL] -> [PII_EMAIL_1]
   - 可逆脱敏: 加密存储原值，返回时可还原
   ```

### Milestone 1.3: 成本控制 + Settings 🔸 进行中

| 功能 | 验收标准 | 状态 | 实现位置 | 差距 |
|------|----------|------|----------|------|
| Token 计数 | 误差 < 1% | ✅ | `pipeline/tokenizer.rs` | tiktoken 精确计数 |
| 成本计算 | 20+ 模型定价 | 🔸 | `handlers/billing.rs` | 需完善定价表 |
| 预算设置 | 日/月限制 | ✅ | `quota/` | 已实现 RPM/TPM/RPD/TPD |
| 成本仪表盘 | 实时更新 | ❌ | - | 无管理界面 |
| 成本告警 | 邮件/Webhook | ❌ | - | 未实现 |
| **Settings 系统** | 配置热更新 | ✅ | `orthic-settings/` | **核心开发完成** |

**Settings 系统进度：**

| 子功能 | 状态 | 说明 |
|--------|------|------|
| 核心类型 | ✅ | Scope, SettingValue, SettingDefinition |
| PostgreSQL Store | ✅ | CRUD + 分层合并 (Tenant → Global) |
| 内存缓存 | ✅ | CachedSettingsStore + CacheStats |
| 热更新订阅 | ✅ | Polling + Redis Pub/Sub (可选) |
| 数据库迁移 | ✅ | 005_settings.sql (3 表 + 17 配置项) |
| 单元测试 | ✅ | 19 passed + 5 doc tests |
| Gateway 集成 | ✅ | EnterpriseHooks + 动态 PII 配置 |
| API 端点 | ✅ | /api/v1/settings/* CRUD |

**待完成任务：**

1. **模型定价表** (优先级: P1)
   ```rust
   // 需要建立 pricing 模块
   pub struct ModelPricing {
       pub model: String,
       pub input_price_per_1k: f64,  // $/1K tokens
       pub output_price_per_1k: f64,
       pub effective_date: DateTime,
   }
   ```

2. **告警系统** (优先级: P2)
   ```
   - Webhook 回调
   - 邮件通知 (SMTP)
   - Slack/飞书集成
   ```

### Milestone 1.4: 用户认证与权限 🔸 进行中

| 功能 | 验收标准 | 状态 | 实现位置 |
|------|----------|------|----------|
| 核心类型 | User/Org/Session/Role | ✅ | `orthic-user/src/types.rs` |
| 数据库迁移 | 17 张用户表 | ✅ | `007_users.sql` |
| Store 实现 | PostgreSQL CRUD | ✅ | `orthic-user/src/store/` |
| JWT 签发/验证 | RS256/HS256 | ✅ | `orthic-user/src/auth/jwt.rs` |
| 密码哈希 | Argon2id | ✅ | `orthic-user/src/auth/password.rs` |
| OrthicError 集成 | 401/402/403_xxxx | ✅ | `orthic-user/src/error.rs` |
| Token 黑名单 | Redis jti 吊销 | ⏳ | - |
| Session 管理 | 多设备/强制登出 | ⏳ | - |
| RBAC 权限检查 | check_permission | 🔸 | `orthic-user/src/rbac/` |
| HTTP API | /auth/*, /users/* | ⏳ | - |

**详细进度：** [m1.4-user/progress.md](./phase1/m1.4-user/progress.md)

---

## Phase 2: Risk Shield (风险防护版)

**目标周期：** 6 周
**当前进度：** 5%
**状态：** ⏳ 待开始

### Milestone 2.1: 输出防护 ⏳

| 功能 | 验收标准 | 状态 | 说明 |
|------|----------|------|------|
| 输出 PII 检测 | 准确率 > 95% | ❌ | 复用输入 PII 检测 |
| **责任风险检测** | 8 种承诺类型 | ❌ | **核心差异化功能** |
| 流式检测 | 延迟 < 100ms | ❌ | 需要滑动窗口机制 |
| 早期终止 | 可配置终止策略 | ❌ | 高风险时中断流 |
| 免责声明注入 | 自定义模板 | ❌ | Response Transform |

### Milestone 2.2: 策略引擎 ⏳

| 功能 | 验收标准 | 状态 | 说明 |
|------|----------|------|------|
| 策略 DSL | 15+ 条件类型 | ❌ | YAML 格式策略定义 |
| 条件组合 | 任意深度嵌套 | ❌ | AND/OR/NOT |
| 动作执行 | 10+ 种动作 | ❌ | 拦截/修改/路由/审计 |
| 策略优先级 | 首次匹配即停止 | ❌ | 优先级排序 |
| 策略测试 | 模拟执行 | ❌ | 测试模式 |

### Milestone 2.3: 成本熔断 🔸

| 功能 | 验收标准 | 状态 | 说明 |
|------|----------|------|------|
| 成本预估 | 误差 < 20% | ✅ | 已实现 Token 预估 |
| 预算熔断 | 响应 < 1ms | ✅ | 配额检查 |
| 智能降级 | 可配置映射 | ❌ | 超预算时降级模型 |
| 异常检测 | 突增 > 300% 告警 | ❌ | 成本异常模式识别 |

---

## Phase 3: Enterprise (企业版)

**目标周期：** 8 周
**当前进度：** 10%
**状态：** ⏳ 待开始

### Milestone 3.1: Prompt 安全

| 功能 | 状态 | 说明 |
|------|------|------|
| Prompt 加密存储 | 🔸 | `encryption/` 基础框架 |
| 细粒度权限 | 🔸 | `auth/rbac.rs` 基础 |
| 版本控制 | ❌ | |
| Prompt 水印 | ❌ | |
| 提取攻击防护 | ❌ | |

### Milestone 3.2: 合规审计

| 功能 | 状态 | 说明 |
|------|------|------|
| 完整审计日志 | ✅ | 已实现 |
| 链式哈希 | ❌ | 日志不可篡改 |
| 日志加密 | 🔸 | 基础框架 |
| 完整性验证 | ❌ | |
| 合规报告 | ❌ | SOC2/HIPAA/GDPR |

### Milestone 3.3: 多租户

| 功能 | 状态 | 说明 |
|------|------|------|
| 租户隔离 | 🔸 | 数据模型已有 |
| 租户配额 | 🔸 | 配额系统支持 |
| 租户计费 | ❌ | |
| 租户管理 | ❌ | |
| 租户层级 | 🔸 | Org/Team 模型 |

---

## Phase 4: Intelligence (智能版)

**目标周期：** 8 周
**当前进度：** 0%
**状态：** ⏳ 待开始

| 功能 | 状态 |
|------|------|
| 智能路由 | ⏳ |
| 会话管理 | ⏳ |
| 质量闭环 | ⏳ |

---

## 基础设施进度

### 已完成 ✅

| 模块 | 描述 |
|------|------|
| DAG Pipeline | 并行/串行阶段执行 |
| Interior Mutability | Handler 并行安全 |
| Connection Pool | HTTP 连接池配置 |
| Telemetry | Prometheus + OpenTelemetry |
| Config | YAML 配置 + 环境变量 |
| Testing | 集成测试 + 基准测试 + 负载测试 |

### 待完成 ⏳

| 模块 | 优先级 |
|------|--------|
| 管理控制台 | P2 |
| CLI 工具 | P2 |
| SDK (Go/Python/JS) | P3 |
| Helm Chart | P2 |

---

## 代码质量

| 指标 | 当前 | 目标 |
|------|------|------|
| 单元测试 | ~30 | 200+ |
| 集成测试 | 17 | 100+ |
| 文档覆盖 | 40% | 90% |
| Clippy warnings | 0 | 0 |

---

*最后更新: 2025-12-23*
