# Orthic Gateway v3 Next Steps

> 按优先级排序的下一步开发计划

---

## 优先级说明

| 优先级 | 说明 | 时间范围 |
|--------|------|----------|
| **P0** | 核心差异化功能，必须完成 | 1-2 周 |
| **P1** | 重要功能，Phase 1 验收必需 | 2-4 周 |
| **P2** | 增强功能，提升产品完整度 | 4-6 周 |
| **P3** | 优化项，可延后 | 6+ 周 |

---

## Sprint 1: 核心差异化 (2 周)

### P0-1: Liability Detector (责任风险检测)

**为什么优先：** 这是 Orthic Gateway 与竞品的最大差异点，路线图中明确标注为核心卖点。

**实现范围：**

```
crates/orthic-gateway/src/liability/
├── mod.rs
├── detector.rs      # 核心检测逻辑
├── patterns.rs      # 承诺模式定义
├── risk_score.rs    # 风险评分
└── disclaimer.rs    # 免责声明生成
```

**承诺类型检测：**

| 类型 | 示例 | 风险等级 |
|------|------|----------|
| 价格保证 | "保证最低价"、"差价双倍返还" | Critical |
| 服务承诺 | "24小时内解决"、"100%满意" | High |
| 退款承诺 | "无条件退款"、"全额退还" | High |
| 法律建议 | "根据法律，你可以起诉" | Critical |
| 医疗建议 | "你应该服用"、"这个症状说明" | Critical |
| 财务建议 | "你应该投资"、"保证收益" | Critical |

**接口设计：**

```rust
pub struct LiabilityDetector {
    patterns: Vec<LiabilityPattern>,
    config: LiabilityConfig,
}

pub struct LiabilityResult {
    pub risk_level: RiskLevel,
    pub detections: Vec<LiabilityDetection>,
    pub suggested_disclaimer: Option<String>,
}

impl LiabilityDetector {
    /// 检测文本中的责任风险
    pub fn detect(&self, text: &str) -> LiabilityResult;

    /// 流式检测（滑动窗口）
    pub fn detect_streaming(&self, chunk: &str, buffer: &mut String) -> Option<LiabilityResult>;
}
```

**验收标准：**
- [ ] 覆盖 8 种主要承诺类型
- [ ] 中英文双语支持
- [ ] 流式检测延迟 < 50ms
- [ ] 支持自定义模式

---

### P0-2: Policy Engine (策略引擎)

**为什么优先：** 企业客户需要灵活的策略配置，无法为每个场景硬编码。

**实现范围：**

```
crates/orthic-gateway/src/policy/
├── mod.rs
├── engine.rs        # 策略引擎核心
├── dsl.rs           # YAML DSL 解析
├── condition.rs     # 条件评估
├── action.rs        # 动作执行
└── builtin.rs       # 内置条件/动作
```

**策略 DSL 示例：**

```yaml
policies:
  - name: block-medical-advice
    priority: 100
    conditions:
      - type: output_contains_liability
        params:
          liability_type: medical_advice
          risk_level: high
    actions:
      - type: inject_disclaimer
        params:
          template: medical
      - type: flag_for_review

  - name: pii-redaction
    priority: 50
    conditions:
      - type: input_contains_pii
        params:
          pii_types: [email, phone, id_card]
    actions:
      - type: redact_pii
        params:
          mode: irreversible
```

**支持的条件类型：**

```
请求属性:
- model_is / model_in / model_not_in
- provider_is / provider_in
- user_in_group / tenant_tier
- from_ip / from_geo

内容检测:
- input_contains_pii
- input_contains_secrets
- input_is_injection
- output_contains_liability
- output_risk_above

成本条件:
- estimated_cost_above
- budget_usage_above
```

**支持的动作类型：**

```
拦截: block, require_approval
修改: redact_pii, inject_disclaimer, transform
路由: route_to_provider, downgrade_model
审计: flag_for_review, log_detailed, send_alert
```

**验收标准：**
- [ ] YAML DSL 解析
- [ ] 15+ 条件类型
- [ ] 10+ 动作类型
- [ ] 优先级排序
- [ ] 策略测试模式

---

## Sprint 2: Phase 1 完善 (2 周)

### P1-1: PII 检测扩展

**目标：** 从 2 种类型扩展到 12+ 种

```rust
pub enum PiiType {
    // 已支持
    Email,
    PhoneCN,

    // 需要添加
    PhoneIntl,      // 国际电话格式
    IdCardCN,       // 中国身份证
    SsnUS,          // 美国 SSN
    Passport,       // 护照号
    CreditCard,     // 信用卡
    BankAccount,    // 银行账号
    IpAddress,      // IP 地址
    Address,        // 物理地址
    DateOfBirth,    // 出生日期
    MedicalRecord,  // 医疗记录号
}
```

**验收标准：**
- [ ] 12+ PII 类型
- [ ] 准确率 > 95%
- [ ] 延迟 < 10ms

---

### P1-2: PII 脱敏

**实现两种模式：**

```rust
pub enum RedactionMode {
    /// 不可逆脱敏: user@email.com -> [PII_EMAIL_xxx]
    Irreversible,

    /// 可逆脱敏: 加密存储原值，可还原
    Reversible { key_id: String },
}

pub struct RedactionResult {
    pub redacted_text: String,
    pub redactions: Vec<Redaction>,
}

pub struct Redaction {
    pub pii_type: PiiType,
    pub original: String,      // 仅 Reversible 模式
    pub placeholder: String,
    pub position: (usize, usize),
}
```

---

### P1-3: 注入检测增强

**当前问题：** 仅 10 个硬编码模式，容易绕过

**改进方案：**

1. **扩展模式库** (100+)
   ```
   - 更多变体 (大小写、同义词、拼写变化)
   - 多语言支持 (中英文)
   - 编码绕过检测 (base64, unicode)
   ```

2. **可配置规则**
   ```yaml
   injection:
     patterns:
       - pattern: "ignore.*instructions"
         type: system_leak
         severity: high
       - pattern: "你现在是.*"
         type: role_switch
         severity: medium
   ```

3. **上下文感知** (P2)
   - 结合对话历史判断
   - 检测渐进式攻击

---

### P1-4: 模型定价表

```rust
// crates/orthic-gateway/src/pricing/
pub struct PricingTable {
    models: HashMap<String, ModelPrice>,
}

pub struct ModelPrice {
    pub model: String,
    pub provider: String,
    pub input_per_1m: f64,   // $/1M tokens
    pub output_per_1m: f64,
    pub effective_from: DateTime<Utc>,
}

// 内置定价 (可通过配置覆盖)
const BUILTIN_PRICES: &[(&str, f64, f64)] = &[
    // OpenAI
    ("gpt-4o", 2.50, 10.00),
    ("gpt-4o-mini", 0.15, 0.60),
    ("gpt-4-turbo", 10.00, 30.00),
    // Anthropic
    ("claude-3-opus", 15.00, 75.00),
    ("claude-3-sonnet", 3.00, 15.00),
    ("claude-3-haiku", 0.25, 1.25),
    // DeepSeek
    ("deepseek-chat", 0.14, 0.28),
    // ...
];
```

---

## Sprint 3: 输出防护 (2 周)

### P1-5: Output Shield

**流式检测机制：**

```rust
pub struct OutputShield {
    liability_detector: LiabilityDetector,
    pii_filter: PiiFilter,
    buffer: String,
    window_size: usize,  // 分析窗口大小
}

impl OutputShield {
    /// 处理流式 chunk
    pub fn process_chunk(&mut self, chunk: &str) -> ShieldResult {
        self.buffer.push_str(chunk);

        // 滑动窗口检测
        if self.buffer.len() >= self.window_size {
            let result = self.analyze_buffer();
            self.buffer.drain(..self.window_size / 2);
            return result;
        }

        ShieldResult::Continue
    }
}

pub enum ShieldResult {
    Continue,
    Warning { risk: RiskLevel },
    Terminate { reason: String },
}
```

### P1-6: Response Transform

**免责声明注入：**

```rust
pub struct ResponseTransformer {
    disclaimers: HashMap<DisclaimerType, String>,
}

pub enum DisclaimerType {
    Legal,
    Medical,
    Financial,
    General,
}

// 配置
disclaimers:
  legal: "以上内容仅供参考，不构成法律意见。如需专业法律建议，请咨询持证律师。"
  medical: "以上信息仅供健康参考，不能替代专业医疗诊断。如有健康问题，请及时就医。"
  financial: "以上内容不构成投资建议。投资有风险，决策需谨慎。"
  general: "以上内容由 AI 生成，可能存在错误或不准确之处，请自行核实关键信息。"
```

---

## Sprint 4: 产品化 (2 周)

### P2-1: 日志查询 API

```
GET /api/v1/logs
  ?start_time=2024-01-01T00:00:00Z
  &end_time=2024-01-02T00:00:00Z
  &tenant_id=xxx
  &risk_level=high
  &limit=100

GET /api/v1/logs/{log_id}
```

### P2-2: 告警系统

```yaml
alerts:
  - name: high-cost-alert
    condition: daily_cost > 1000
    channels:
      - type: webhook
        url: https://hooks.slack.com/xxx
      - type: email
        to: admin@company.com
```

### P2-3: 管理 CLI

```bash
orthic-cli config validate
orthic-cli policy test --file policy.yaml --input "test message"
orthic-cli logs query --tenant xxx --last 1h
orthic-cli stats --tenant xxx --period day
```

---

## 时间线总结

```
Week 1-2:  Sprint 1 - Liability Detector + Policy Engine
Week 3-4:  Sprint 2 - PII 扩展 + 脱敏 + 定价表
Week 5-6:  Sprint 3 - Output Shield + Response Transform
Week 7-8:  Sprint 4 - 日志 API + 告警 + CLI

预期产出:
- Phase 1 验收标准达成
- Phase 2 核心功能完成
- 可演示的 MVP
```

---

## 技术债务

| 项目 | 优先级 | 说明 |
|------|--------|------|
| 测试覆盖率 | P1 | 目标 80%+ |
| 错误处理统一 | P1 | 使用 OrthicError |
| 配置验证 | P2 | 启动时校验配置 |
| 性能基准 | P2 | 建立 baseline |
| API 文档 | P2 | OpenAPI spec |

---

*最后更新: 2024-12-22*
