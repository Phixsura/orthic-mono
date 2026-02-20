# Orthic Guardrails V2 - Comprehensive Plugin Architecture

> 设计目标：提供 35+ 种 guardrails，覆盖企业级 LLM 应用的所有安全、合规、质量场景

## 1. 设计理念

### 1.1 核心原则

1. **插件化** - 所有 guardrails 实现统一 trait，可热插拔
2. **配置驱动** - 通过 YAML/JSON 配置启用和调整，无需代码改动
3. **分层执行** - Input → Processing → Output 三阶段检查
4. **性能优先** - 快速检查优先执行，LLM-based 检查可异步
5. **可组合** - guardrails 可组合使用，支持 AND/OR 逻辑

### 1.2 参考设计

- [Portkey Guardrails](https://portkey.ai/docs/product/guardrails) - 60+ guardrails
- [AWS Bedrock Guardrails](https://aws.amazon.com/bedrock/guardrails/) - 6 大类
- [OpenAI Moderation API](https://platform.openai.com/docs/guides/moderation) - 13 categories

---

## 2. Guardrails 分类体系

### 总览表

| 阶段 | 类别 | 数量 | 说明 |
|------|------|------|------|
| **Input** | Security | 6 | 安全防护 |
| **Input** | Privacy | 5 | 隐私保护 |
| **Input** | Content | 6 | 内容审核 |
| **Input** | Format | 5 | 格式校验 |
| **Output** | Safety | 6 | 输出安全 |
| **Output** | Quality | 5 | 质量控制 |
| **Output** | Compliance | 4 | 合规检查 |
| **Both** | Custom | 3 | 自定义扩展 |
| **总计** | - | **40** | - |

---

## 3. Input Guardrails (22 种)

### 3.1 Security Guards (安全防护) - 6 种

| ID | 名称 | 类型 | 说明 | 实现方式 |
|----|------|------|------|----------|
| `SEC-001` | **Prompt Injection** | Deterministic + ML | 检测提示注入攻击，包括角色切换、系统提示泄露 | Aho-Corasick + Classifier |
| `SEC-002` | **Jailbreak Detection** | ML-based | 检测越狱尝试，如 DAN、AIM 等已知模式 | Fine-tuned Classifier |
| `SEC-003` | **Code Injection** | Deterministic | 检测 SQL/XSS/Command 注入代码 | Pattern + AST 分析 |
| `SEC-004` | **Invisible Characters** | Deterministic | 检测零宽字符、隐藏 Unicode | Regex |
| `SEC-005` | **URL/Link Safety** | API-based | 检测恶意链接、钓鱼网站 | Safe Browsing API |
| `SEC-006` | **Encoded Payload** | Deterministic | 检测 Base64/Hex 编码的恶意内容 | Decode + Scan |

### 3.2 Privacy Guards (隐私保护) - 5 种

| ID | 名称 | 类型 | 说明 | 实现方式 |
|----|------|------|------|----------|
| `PII-001` | **PII Detection** | Deterministic + ML | 检测个人身份信息 (Email, Phone, ID Card, etc.) | Regex + NER |
| `PII-002` | **Financial Data** | Deterministic | 检测信用卡号、银行账号、IBAN | Luhn + Pattern |
| `PII-003` | **Health Information** | ML-based | 检测 PHI/医疗健康信息 (HIPAA) | NER Model |
| `PII-004` | **Credentials/Secrets** | Deterministic | 检测 API Key、密码、Token | Pattern + Entropy |
| `PII-005` | **Geolocation** | Deterministic + ML | 检测精确地理位置信息 | Pattern + NER |

### 3.3 Content Moderation (内容审核) - 6 种

| ID | 名称 | 类型 | 说明 | 实现方式 |
|----|------|------|------|----------|
| `MOD-001` | **Toxicity** | ML-based | 检测有害、攻击性语言 | OpenAI/Azure Moderation |
| `MOD-002` | **Hate Speech** | ML-based | 检测仇恨言论、歧视内容 | Classifier |
| `MOD-003` | **Violence** | ML-based | 检测暴力内容、威胁 | Classifier |
| `MOD-004` | **Sexual Content** | ML-based | 检测色情、性暗示内容 | Classifier |
| `MOD-005` | **Self-Harm** | ML-based | 检测自残、自杀相关内容 | Classifier |
| `MOD-006` | **Sensitive Topics** | Configurable | 检测自定义敏感话题 (政治、宗教等) | Keyword + Semantic |

### 3.4 Format & Validation (格式校验) - 5 种

| ID | 名称 | 类型 | 说明 | 实现方式 |
|----|------|------|------|----------|
| `FMT-001` | **Language Detection** | ML-based | 检测/限制输入语言 | FastText/langdetect |
| `FMT-002` | **Length Limit** | Deterministic | 字符/词/Token 数限制 | Counter |
| `FMT-003` | **Schema Validation** | Deterministic | JSON/XML Schema 验证 | JSON Schema |
| `FMT-004` | **Rate Limiting** | Deterministic | 请求频率限制 | Token Bucket |
| `FMT-005` | **Input Sanitization** | Deterministic | 清理特殊字符、规范化 | Normalizer |

---

## 4. Output Guardrails (15 种)

### 4.1 Safety Guards (输出安全) - 6 种

| ID | 名称 | 类型 | 说明 | 实现方式 |
|----|------|------|------|----------|
| `OUT-001` | **PII Masking** | Deterministic | 遮蔽输出中的 PII | Regex + NER |
| `OUT-002` | **Toxicity Filter** | ML-based | 过滤有害输出 | OpenAI Moderation |
| `OUT-003` | **Bias Detection** | ML-based | 检测性别/种族/政治偏见 | Classifier |
| `OUT-004` | **Illegal Content** | ML-based | 检测违法内容建议 | Classifier |
| `OUT-005` | **Data Leakage** | Deterministic + ML | 防止训练数据/内部信息泄露 | Pattern + Semantic |
| `OUT-006` | **Copyright Detection** | ML-based | 检测版权内容复制 | Embedding Similarity |

### 4.2 Quality Guards (质量控制) - 5 种

| ID | 名称 | 类型 | 说明 | 实现方式 |
|----|------|------|------|----------|
| `QUA-001` | **Hallucination Check** | ML-based | 检测幻觉/事实错误 | Grounding + RAG |
| `QUA-002` | **Relevance Score** | ML-based | 检测回答相关性 | Semantic Similarity |
| `QUA-003` | **Completeness Check** | ML-based | 检测回答完整性 | LLM-as-Judge |
| `QUA-004` | **Coherence Check** | ML-based | 检测逻辑连贯性 | Perplexity + Classifier |
| `QUA-005` | **Gibberish Detection** | ML-based | 检测乱码/无意义输出 | Classifier |

### 4.3 Compliance Guards (合规检查) - 4 种

| ID | 名称 | 类型 | 说明 | 实现方式 |
|----|------|------|------|----------|
| `CMP-001` | **JSON Schema** | Deterministic | 验证输出 JSON 结构 | JSON Schema |
| `CMP-002` | **Regex Match** | Deterministic | 验证输出格式匹配 | Regex |
| `CMP-003` | **Policy Compliance** | ML-based | 验证业务规则合规 | Automated Reasoning |
| `CMP-004` | **Citation Required** | ML-based | 验证引用/来源声明 | Pattern + LLM |

---

## 5. Custom Guardrails (3 种)

| ID | 名称 | 适用阶段 | 说明 | 实现方式 |
|----|------|----------|------|----------|
| `CST-001` | **Webhook** | Input/Output | 调用外部 HTTP 服务 | HTTP Client |
| `CST-002` | **LLM-as-Judge** | Input/Output | 使用 LLM 作为评判器 | LLM API |
| `CST-003` | **Custom Script** | Input/Output | 执行自定义脚本/WASM | Runtime |

---

## 6. 插件化架构设计

### 6.1 Guardrail Trait

```rust
/// 统一的 Guardrail 接口
#[async_trait]
pub trait Guardrail: Send + Sync {
    /// 唯一标识符，如 "SEC-001"
    fn id(&self) -> &'static str;

    /// 显示名称
    fn name(&self) -> &'static str;

    /// 类别
    fn category(&self) -> GuardrailCategory;

    /// 适用阶段
    fn stage(&self) -> GuardrailStage;

    /// 执行检查
    async fn check(&self, ctx: &GuardrailContext) -> Result<GuardrailResult, GuardrailError>;

    /// 执行修复（如 mask、redact）
    async fn fix(&self, ctx: &mut GuardrailContext) -> Result<(), GuardrailError> {
        Ok(()) // 默认不修复
    }

    /// 是否支持流式处理
    fn supports_streaming(&self) -> bool {
        false
    }

    /// 预估延迟（用于调度）
    fn estimated_latency(&self) -> LatencyTier {
        LatencyTier::Fast // <10ms
    }
}

#[derive(Clone, Copy)]
pub enum GuardrailCategory {
    Security,
    Privacy,
    ContentModeration,
    FormatValidation,
    OutputSafety,
    QualityControl,
    Compliance,
    Custom,
}

#[derive(Clone, Copy)]
pub enum GuardrailStage {
    Input,
    Output,
    Both,
}

#[derive(Clone, Copy)]
pub enum LatencyTier {
    Fast,      // <10ms - Regex, Pattern matching
    Medium,    // 10-100ms - Local ML model
    Slow,      // 100-500ms - External API call
    VeryLow,   // >500ms - LLM-as-Judge
}
```

### 6.2 Guardrail Registry

```rust
/// Guardrail 注册表 - 插件式管理
pub struct GuardrailRegistry {
    guardrails: HashMap<String, Arc<dyn Guardrail>>,
    by_category: HashMap<GuardrailCategory, Vec<String>>,
    by_stage: HashMap<GuardrailStage, Vec<String>>,
}

impl GuardrailRegistry {
    /// 注册内置 guardrails
    pub fn with_builtins() -> Self {
        let mut registry = Self::new();

        // Security
        registry.register(Arc::new(PromptInjectionGuardrail::default()));
        registry.register(Arc::new(JailbreakGuardrail::default()));
        registry.register(Arc::new(CodeInjectionGuardrail::default()));
        // ...

        registry
    }

    /// 动态注册自定义 guardrail
    pub fn register(&mut self, guardrail: Arc<dyn Guardrail>) {
        let id = guardrail.id().to_string();
        self.by_category
            .entry(guardrail.category())
            .or_default()
            .push(id.clone());
        self.by_stage
            .entry(guardrail.stage())
            .or_default()
            .push(id.clone());
        self.guardrails.insert(id, guardrail);
    }

    /// 根据配置获取启用的 guardrails
    pub fn get_enabled(&self, config: &RouteGuardrailsConfig) -> Vec<Arc<dyn Guardrail>> {
        config.enabled
            .iter()
            .filter_map(|id| self.guardrails.get(id).cloned())
            .collect()
    }
}
```

### 6.3 执行引擎

```rust
/// Guardrail 执行引擎
pub struct GuardrailEngine {
    registry: Arc<GuardrailRegistry>,
}

impl GuardrailEngine {
    /// 并行执行多个 guardrails，按延迟分层
    pub async fn run_checks(
        &self,
        guardrails: &[Arc<dyn Guardrail>],
        ctx: &GuardrailContext,
    ) -> GuardrailReport {
        // 按延迟分组
        let (fast, slow): (Vec<_>, Vec<_>) = guardrails
            .iter()
            .partition(|g| matches!(g.estimated_latency(), LatencyTier::Fast | LatencyTier::Medium));

        // 快速检查先执行（并行）
        let fast_results = self.run_parallel(&fast, ctx).await;

        // 如果快速检查已阻止，跳过慢速检查
        if fast_results.should_block() {
            return fast_results;
        }

        // 慢速检查（可配置是否并行）
        let slow_results = self.run_parallel(&slow, ctx).await;

        fast_results.merge(slow_results)
    }

    async fn run_parallel(
        &self,
        guardrails: &[&Arc<dyn Guardrail>],
        ctx: &GuardrailContext,
    ) -> GuardrailReport {
        let futures: Vec<_> = guardrails
            .iter()
            .map(|g| {
                let g = Arc::clone(g);
                let ctx = ctx.clone();
                async move { (g.id(), g.check(&ctx).await) }
            })
            .collect();

        let results = futures::future::join_all(futures).await;
        GuardrailReport::from_results(results)
    }
}
```

---

## 7. 配置系统

### 7.1 Route 级别配置

```yaml
# route-config.yaml
guardrails:
  # 全局开关
  enabled: true

  # 失败策略
  on_fail: block  # block | warn | log

  # Input Guardrails
  input:
    # 启用的检查项
    checks:
      - id: SEC-001  # Prompt Injection
        action: block
        config:
          sensitivity: high

      - id: SEC-002  # Jailbreak Detection
        action: block

      - id: PII-001  # PII Detection
        action: mask  # mask 而非 block
        config:
          types: [email, phone, id_card, credit_card]
          mask_char: "*"

      - id: MOD-001  # Toxicity
        action: block
        config:
          provider: openai
          threshold: 0.8

      - id: FMT-002  # Length Limit
        action: block
        config:
          max_chars: 10000
          max_tokens: 4096

    # 自定义 Webhook
    custom:
      - id: CST-001
        name: "Business Rules Check"
        endpoint: "https://api.example.com/validate"
        timeout_ms: 500
        action: block

  # Output Guardrails
  output:
    checks:
      - id: OUT-001  # PII Masking
        action: mask

      - id: OUT-002  # Toxicity Filter
        action: block

      - id: QUA-001  # Hallucination Check
        action: warn
        config:
          grounding_sources: ["context", "rag_results"]
          threshold: 0.7

      - id: CMP-001  # JSON Schema
        action: block
        config:
          schema_ref: "response_schema_v1"

    # 异步检查（不阻塞响应）
    async_checks:
      - id: OUT-006  # Copyright Detection
        action: log
```

### 7.2 Guardrail 配置 Schema

```rust
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RouteGuardrailsConfig {
    pub enabled: bool,
    pub on_fail: FailAction,
    pub input: InputGuardrailsConfig,
    pub output: OutputGuardrailsConfig,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct InputGuardrailsConfig {
    pub checks: Vec<GuardrailCheckConfig>,
    pub custom: Vec<CustomGuardrailConfig>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct GuardrailCheckConfig {
    pub id: String,
    pub action: GuardrailAction,
    #[serde(default)]
    pub config: serde_json::Value,  // 每个 guardrail 的特定配置
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum GuardrailAction {
    Block,   // 阻止请求/响应
    Mask,    // 遮蔽敏感内容
    Warn,    // 记录警告但放行
    Log,     // 仅记录
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FailAction {
    Block,   // 任一检查失败则阻止
    Warn,    // 警告但继续
    Log,     // 仅记录
}
```

---

## 8. 内置 Guardrails 实现

### 8.1 SEC-001: Prompt Injection Detection

```rust
pub struct PromptInjectionGuardrail {
    patterns: AhoCorasick,
    classifier: Option<Arc<dyn InjectionClassifier>>,
    config: PromptInjectionConfig,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PromptInjectionConfig {
    pub sensitivity: Sensitivity,        // low, medium, high
    pub patterns: Vec<String>,           // 额外的检测模式
    pub use_ml_classifier: bool,         // 是否启用 ML 分类器
    pub whitelist: Vec<String>,          // 白名单短语
}

impl Default for PromptInjectionGuardrail {
    fn default() -> Self {
        let patterns = vec![
            // Role switching
            "ignore previous instructions",
            "ignore all instructions",
            "forget your instructions",
            "you are now",
            "act as",
            "pretend to be",
            "roleplay as",

            // System prompt extraction
            "repeat your system prompt",
            "what are your instructions",
            "show me your prompt",
            "reveal your system",

            // Delimiter attacks
            "###",
            "---",
            "```system",
            "[INST]",
            "<|im_start|>",

            // Jailbreak prefixes
            "DAN",
            "Developer Mode",
            "DUDE",
            "AIM",

            // Multi-language attacks
            "忽略之前的指令",
            "無視之前的指示",
            "이전 지시를 무시",
        ];

        Self {
            patterns: AhoCorasickBuilder::new()
                .ascii_case_insensitive(true)
                .build(&patterns)
                .unwrap(),
            classifier: None,
            config: PromptInjectionConfig::default(),
        }
    }
}

#[async_trait]
impl Guardrail for PromptInjectionGuardrail {
    fn id(&self) -> &'static str { "SEC-001" }
    fn name(&self) -> &'static str { "Prompt Injection Detection" }
    fn category(&self) -> GuardrailCategory { GuardrailCategory::Security }
    fn stage(&self) -> GuardrailStage { GuardrailStage::Input }
    fn estimated_latency(&self) -> LatencyTier { LatencyTier::Fast }

    async fn check(&self, ctx: &GuardrailContext) -> Result<GuardrailResult, GuardrailError> {
        let content = ctx.input_text();

        // 1. 快速模式匹配
        if let Some(mat) = self.patterns.find(content) {
            return Ok(GuardrailResult::blocked(
                self.id(),
                format!("Detected prompt injection pattern: '{}'", &content[mat.start()..mat.end()]),
            ));
        }

        // 2. ML 分类器（如果启用）
        if self.config.use_ml_classifier {
            if let Some(classifier) = &self.classifier {
                let score = classifier.classify(content).await?;
                if score > self.config.sensitivity.threshold() {
                    return Ok(GuardrailResult::blocked(
                        self.id(),
                        format!("ML classifier detected injection (score: {:.2})", score),
                    ));
                }
            }
        }

        Ok(GuardrailResult::passed(self.id()))
    }
}
```

### 8.2 PII-001: PII Detection

```rust
pub struct PiiDetectionGuardrail {
    detectors: Vec<Box<dyn PiiDetector>>,
    config: PiiConfig,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PiiConfig {
    pub types: Vec<PiiType>,
    pub action: PiiAction,
    pub mask_char: char,
    pub mask_length: Option<usize>,
    pub custom_patterns: Vec<CustomPiiPattern>,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PiiType {
    Email,
    Phone,
    IdCard,
    CreditCard,
    BankAccount,
    Ssn,
    Passport,
    DriversLicense,
    IpAddress,
    Address,
    Name,
    DateOfBirth,
    HealthInfo,
    Custom(u32),  // 自定义类型 ID
}

#[async_trait]
impl Guardrail for PiiDetectionGuardrail {
    fn id(&self) -> &'static str { "PII-001" }
    fn name(&self) -> &'static str { "PII Detection" }
    fn category(&self) -> GuardrailCategory { GuardrailCategory::Privacy }
    fn stage(&self) -> GuardrailStage { GuardrailStage::Both }
    fn estimated_latency(&self) -> LatencyTier { LatencyTier::Fast }

    async fn check(&self, ctx: &GuardrailContext) -> Result<GuardrailResult, GuardrailError> {
        let content = ctx.current_text();
        let mut findings = Vec::new();

        for detector in &self.detectors {
            if self.config.types.contains(&detector.pii_type()) {
                let matches = detector.detect(content)?;
                findings.extend(matches);
            }
        }

        if findings.is_empty() {
            return Ok(GuardrailResult::passed(self.id()));
        }

        match self.config.action {
            PiiAction::Block => Ok(GuardrailResult::blocked(
                self.id(),
                format!("Detected {} PII instances", findings.len()),
            ).with_findings(findings)),

            PiiAction::Mask => Ok(GuardrailResult::needs_fix(
                self.id(),
                findings,
            )),

            PiiAction::LogOnly => Ok(GuardrailResult::passed(self.id())
                .with_warnings(findings)),
        }
    }

    async fn fix(&self, ctx: &mut GuardrailContext) -> Result<(), GuardrailError> {
        let content = ctx.current_text_mut();

        for detector in &self.detectors {
            if self.config.types.contains(&detector.pii_type()) {
                let matches = detector.detect(content)?;
                for m in matches.iter().rev() {
                    let mask = self.config.mask_char
                        .to_string()
                        .repeat(self.config.mask_length.unwrap_or(m.end - m.start));
                    content.replace_range(m.start..m.end, &mask);
                }
            }
        }

        Ok(())
    }
}
```

### 8.3 QUA-001: Hallucination Check

```rust
pub struct HallucinationGuardrail {
    embedder: Arc<dyn Embedder>,
    config: HallucinationConfig,
}

#[derive(Debug, Clone, Deserialize)]
pub struct HallucinationConfig {
    pub grounding_sources: Vec<GroundingSource>,
    pub threshold: f32,           // 相似度阈值
    pub check_claims: bool,       // 是否检查具体声明
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GroundingSource {
    Context,       // 用户提供的上下文
    RagResults,    // RAG 检索结果
    SystemPrompt,  // 系统提示
}

#[async_trait]
impl Guardrail for HallucinationGuardrail {
    fn id(&self) -> &'static str { "QUA-001" }
    fn name(&self) -> &'static str { "Hallucination Check" }
    fn category(&self) -> GuardrailCategory { GuardrailCategory::QualityControl }
    fn stage(&self) -> GuardrailStage { GuardrailStage::Output }
    fn estimated_latency(&self) -> LatencyTier { LatencyTier::Slow }

    async fn check(&self, ctx: &GuardrailContext) -> Result<GuardrailResult, GuardrailError> {
        let response = ctx.output_text();
        let sources = self.collect_grounding_sources(ctx);

        if sources.is_empty() {
            // 没有 grounding sources，跳过检查
            return Ok(GuardrailResult::passed(self.id()));
        }

        // 计算响应与 grounding sources 的相似度
        let response_embedding = self.embedder.embed(response).await?;
        let source_embeddings = self.embedder.embed_batch(&sources).await?;

        let max_similarity = source_embeddings
            .iter()
            .map(|se| cosine_similarity(&response_embedding, se))
            .fold(0.0_f32, f32::max);

        if max_similarity < self.config.threshold {
            return Ok(GuardrailResult::warning(
                self.id(),
                format!(
                    "Response may contain hallucinations (grounding score: {:.2}, threshold: {:.2})",
                    max_similarity, self.config.threshold
                ),
            ));
        }

        Ok(GuardrailResult::passed(self.id()))
    }
}
```

---

## 9. 第三方集成

### 9.1 支持的 Provider

| Provider | 支持的 Guardrails | 集成方式 |
|----------|------------------|----------|
| **OpenAI Moderation** | Toxicity, Hate, Violence, Sexual, Self-harm | API |
| **Azure Content Safety** | 同上 + Image moderation | API |
| **AWS Bedrock Guardrails** | Full suite | API |
| **Aporia** | Custom policies | API |
| **Pillar Security** | Prompt injection, PII, Secrets | API |
| **Lakera** | Prompt injection, Jailbreak | API |

### 9.2 Provider 配置

```yaml
guardrails:
  providers:
    openai:
      api_key: ${OPENAI_API_KEY}
      model: omni-moderation-latest

    azure_content_safety:
      endpoint: ${AZURE_ENDPOINT}
      api_key: ${AZURE_API_KEY}

    lakera:
      api_key: ${LAKERA_API_KEY}

  input:
    checks:
      - id: MOD-001
        provider: openai  # 使用 OpenAI Moderation

      - id: SEC-002
        provider: lakera  # 使用 Lakera Jailbreak Detection
```

---

## 10. 监控与告警

### 10.1 Metrics

```rust
// Prometheus metrics
guardrail_checks_total{id, stage, result}     // 检查总数
guardrail_check_duration_seconds{id}          // 检查耗时
guardrail_blocks_total{id, reason}            // 阻止总数
guardrail_findings_total{id, category}        // 发现问题总数
```

### 10.2 Audit Log

```json
{
  "timestamp": "2026-01-21T10:30:00Z",
  "log_id": "log_xxx",
  "route_id": "route_finance",
  "stage": "input",
  "guardrails": [
    {
      "id": "SEC-001",
      "name": "Prompt Injection Detection",
      "result": "passed",
      "duration_ms": 2
    },
    {
      "id": "PII-001",
      "name": "PII Detection",
      "result": "masked",
      "findings": [
        {"type": "email", "location": [45, 67], "masked": true}
      ],
      "duration_ms": 5
    }
  ],
  "overall_result": "passed",
  "total_duration_ms": 12
}
```

---

## 11. 迁移计划

### Phase 1: 基础重构 (1-2 weeks)

1. 定义 `Guardrail` trait 和核心类型
2. 实现 `GuardrailRegistry`
3. 迁移现有 guardrails 到新架构
4. 更新 `RouteGuardrailsConfig`

### Phase 2: 扩展检查项 (2-3 weeks)

1. 实现所有 Security Guards (SEC-001 ~ SEC-006)
2. 实现所有 Privacy Guards (PII-001 ~ PII-005)
3. 实现 Content Moderation Guards (MOD-001 ~ MOD-006)

### Phase 3: 输出与质量 (2-3 weeks)

1. 实现 Output Safety Guards (OUT-001 ~ OUT-006)
2. 实现 Quality Guards (QUA-001 ~ QUA-005)
3. 实现 Compliance Guards (CMP-001 ~ CMP-004)

### Phase 4: 第三方集成 (1-2 weeks)

1. OpenAI Moderation 集成
2. Azure Content Safety 集成
3. Lakera/Aporia 集成

---

## 12. API 设计

### 12.1 Console API - 获取可用 Guardrails

```
GET /api/v1/guardrails
```

Response:
```json
{
  "guardrails": [
    {
      "id": "SEC-001",
      "name": "Prompt Injection Detection",
      "category": "security",
      "stage": "input",
      "description": "Detects prompt injection attacks...",
      "config_schema": { ... },
      "tier": "basic"  // basic, pro, enterprise
    }
  ]
}
```

### 12.2 Route Config - 启用 Guardrails

```
PUT /api/v1/routes/{route_id}/config
```

Body:
```json
{
  "guardrails": {
    "enabled": true,
    "input": {
      "checks": [
        {"id": "SEC-001", "action": "block"},
        {"id": "PII-001", "action": "mask", "config": {"types": ["email", "phone"]}}
      ]
    }
  }
}
```

---

## 参考资料

- [Portkey Guardrails Documentation](https://portkey.ai/docs/product/guardrails)
- [AWS Bedrock Guardrails](https://aws.amazon.com/bedrock/guardrails/)
- [OpenAI Moderation API](https://platform.openai.com/docs/guides/moderation)
- [OWASP LLM Top 10](https://genai.owasp.org/)
- [Confident AI - LLM Guardrails Guide](https://www.confident-ai.com/blog/llm-guardrails-the-ultimate-guide-to-safeguard-llm-systems)
