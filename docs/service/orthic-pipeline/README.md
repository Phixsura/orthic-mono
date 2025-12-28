# orthic-pipeline

Generic DAG Pipeline Framework - 通用 DAG 管道框架

## 简介

orthic-pipeline 提供通用的 DAG (有向无环图) 管道框架，用于构建可组合的请求处理流水线。每个管道由多个阶段 (Phase) 组成，阶段包含多个步骤 (Step)，步骤包含处理器 (Handler)。

## 核心概念

```
Pipeline
  └── Phase (pre_request, pre_forward, post_response)
        └── Step (逻辑分组)
              └── Handler (实际处理单元)
```

| 概念 | 说明 |
|------|------|
| Pipeline | 完整的处理管道，包含多个阶段 |
| Phase | 处理阶段，包含多个步骤 |
| Step | 逻辑步骤，包含一个或多个处理器 |
| Handler | 实际执行处理逻辑的单元 |

## 使用示例

### 定义上下文

```rust
use std::collections::HashMap;

struct RequestContext {
    request_id: String,
    user_id: Option<String>,
    data: HashMap<String, String>,
    should_continue: bool,
}
```

### 实现 Handler

```rust
use orthic_pipeline::Handler;
use orthic_common::OrthicError;
use async_trait::async_trait;

struct AuthHandler;

#[async_trait]
impl Handler<RequestContext> for AuthHandler {
    fn name(&self) -> &'static str {
        "auth"
    }

    async fn handle(&self, ctx: &mut RequestContext) -> Result<(), OrthicError> {
        // 验证认证
        if ctx.data.get("api_key").is_none() {
            return Err(OrthicError::unauthorized("API key required"));
        }
        ctx.user_id = Some("user_123".into());
        Ok(())
    }
}

struct QuotaHandler;

#[async_trait]
impl Handler<RequestContext> for QuotaHandler {
    fn name(&self) -> &'static str {
        "quota"
    }

    async fn handle(&self, ctx: &mut RequestContext) -> Result<(), OrthicError> {
        // 检查配额
        // ...
        Ok(())
    }
}

struct BillingHandler;

#[async_trait]
impl Handler<RequestContext> for BillingHandler {
    fn name(&self) -> &'static str {
        "billing"
    }

    async fn handle(&self, ctx: &mut RequestContext) -> Result<(), OrthicError> {
        // 计费处理
        // ...
        Ok(())
    }
}
```

### 构建 Pipeline

```rust
use orthic_pipeline::{Pipeline, Phase, Step};

let pipeline = Pipeline::builder()
    // 请求前阶段：认证和验证
    .pre_request(
        Phase::sequential("identity")
            .with_step(
                Step::new("auth")
                    .with_handler(Box::new(AuthHandler))
            )
            .with_step(
                Step::new("validate")
                    .with_handler(Box::new(ValidateHandler))
            )
    )
    // 转发前阶段：资源预留
    .pre_forward(
        Phase::sequential("resource")
            .with_step(
                Step::new("quota")
                    .with_handler(Box::new(QuotaHandler))
            )
            .with_step(
                Step::new("credit")
                    .with_handler(Box::new(CreditHandler))
            )
    )
    // 响应后阶段：结算
    .post_response(
        Phase::sequential("finalize")
            .with_step(
                Step::new("billing")
                    .with_handler(Box::new(BillingHandler))
            )
            .with_step(
                Step::new("audit")
                    .with_handler(Box::new(AuditHandler))
            )
    )
    .build();
```

### 执行 Pipeline

```rust
let mut ctx = RequestContext {
    request_id: "req_123".into(),
    user_id: None,
    data: HashMap::new(),
    should_continue: true,
};

// 执行 pre_request 阶段
pipeline.execute_pre_request(&mut ctx).await?;

// ... 转发请求到 LLM ...

// 执行 pre_forward 阶段
pipeline.execute_pre_forward(&mut ctx).await?;

// ... 获取响应 ...

// 执行 post_response 阶段
pipeline.execute_post_response(&mut ctx).await?;
```

## 核心类型

### Handler Trait

```rust
#[async_trait]
pub trait Handler<Ctx>: Send + Sync {
    /// 处理器名称
    fn name(&self) -> &'static str;

    /// 执行处理逻辑
    async fn handle(&self, ctx: &mut Ctx) -> Result<(), OrthicError>;

    /// 是否应该跳过此处理器
    fn should_skip(&self, _ctx: &Ctx) -> bool {
        false
    }
}

/// 类型擦除的 Handler
pub type BoxHandler<Ctx> = Box<dyn Handler<Ctx>>;
```

### Step

```rust
pub struct Step<Ctx> {
    name: String,
    handlers: Vec<BoxHandler<Ctx>>,
}

impl<Ctx> Step<Ctx> {
    pub fn new(name: impl Into<String>) -> Self;
    pub fn with_handler(self, handler: BoxHandler<Ctx>) -> Self;
}
```

### Phase

```rust
pub struct Phase<Ctx> {
    name: String,
    steps: Vec<Step<Ctx>>,
    execution_mode: ExecutionMode,
}

pub enum ExecutionMode {
    Sequential,  // 顺序执行
    Parallel,    // 并行执行
}

impl<Ctx> Phase<Ctx> {
    pub fn sequential(name: impl Into<String>) -> Self;
    pub fn parallel(name: impl Into<String>) -> Self;
    pub fn with_step(self, step: Step<Ctx>) -> Self;
}
```

### Pipeline

```rust
pub struct Pipeline<Ctx> {
    pre_request: Option<Phase<Ctx>>,
    pre_forward: Option<Phase<Ctx>>,
    post_response: Option<Phase<Ctx>>,
}

impl<Ctx> Pipeline<Ctx> {
    pub fn builder() -> PipelineBuilder<Ctx>;
}

pub struct PipelineBuilder<Ctx> {
    // ...
}

impl<Ctx> PipelineBuilder<Ctx> {
    pub fn pre_request(self, phase: Phase<Ctx>) -> Self;
    pub fn pre_forward(self, phase: Phase<Ctx>) -> Self;
    pub fn post_response(self, phase: Phase<Ctx>) -> Self;
    pub fn build(self) -> Pipeline<Ctx>;
}
```

### Execution

执行追踪：

```rust
pub struct Execution {
    pub phase: String,
    pub step: String,
    pub handler: String,
    pub duration: Duration,
    pub result: ExecutionResult,
}

pub enum ExecutionResult {
    Success,
    Skipped,
    Error(String),
}
```

## 在 Airlock Gateway 中的应用

```rust
// airlock-gateway 中的 PipelineProcessor
use orthic_pipeline::{Pipeline, Phase, Step};

pub struct PipelineProcessor {
    pipeline: Pipeline<PipelineContext>,
}

impl PipelineProcessor {
    pub fn new(/* handlers */) -> Self {
        let pipeline = Pipeline::builder()
            // pre_request: 身份验证
            .pre_request(
                Phase::sequential("identity")
                    .with_step(Step::new("auth").with_handler(auth_handler))
                    .with_step(Step::new("filter").with_handler(filter_handler))
                    .with_step(Step::new("ratelimit").with_handler(ratelimit_handler))
            )
            // pre_forward: 资源预留
            .pre_forward(
                Phase::sequential("resource")
                    .with_step(Step::new("tokenize").with_handler(tokenize_handler))
                    .with_step(Step::new("quota").with_handler(quota_handler))
                    .with_step(Step::new("credit").with_handler(credit_handler))
                    .with_step(Step::new("audit").with_handler(audit_handler))
            )
            // post_response: 结算
            .post_response(
                Phase::sequential("finalize")
                    .with_step(Step::new("billing").with_handler(billing_handler))
                    .with_step(Step::new("usage").with_handler(usage_handler))
                    .with_step(Step::new("audit_log").with_handler(audit_log_handler))
            )
            .build();

        Self { pipeline }
    }
}
```

## 执行流程

```
┌─────────────────────────────────────────────────────────────────────┐
│                         Request Arrives                              │
└─────────────────────────────────────────────────────────────────────┘
                                │
                                ▼
┌─────────────────────────────────────────────────────────────────────┐
│                      pre_request Phase                               │
│  ┌─────────┐   ┌─────────┐   ┌───────────┐                         │
│  │  Auth   │──▶│ Filter  │──▶│ RateLimit │                         │
│  └─────────┘   └─────────┘   └───────────┘                         │
└─────────────────────────────────────────────────────────────────────┘
                                │
                                ▼
┌─────────────────────────────────────────────────────────────────────┐
│                      pre_forward Phase                               │
│  ┌──────────┐   ┌─────────┐   ┌────────┐   ┌─────────┐             │
│  │ Tokenize │──▶│  Quota  │──▶│ Credit │──▶│  Audit  │             │
│  └──────────┘   └─────────┘   └────────┘   └─────────┘             │
└─────────────────────────────────────────────────────────────────────┘
                                │
                                ▼
                    ┌───────────────────┐
                    │   Forward to LLM  │
                    └───────────────────┘
                                │
                                ▼
┌─────────────────────────────────────────────────────────────────────┐
│                     post_response Phase                              │
│  ┌──────────┐   ┌─────────┐   ┌───────────┐                        │
│  │ Billing  │──▶│  Usage  │──▶│ Audit Log │                        │
│  └──────────┘   └─────────┘   └───────────┘                        │
└─────────────────────────────────────────────────────────────────────┘
                                │
                                ▼
                    ┌───────────────────┐
                    │  Return Response  │
                    └───────────────────┘
```

## 模块结构

```
orthic-pipeline/
├── src/
│   ├── lib.rs              # 库入口
│   ├── handler.rs          # Handler trait
│   ├── step.rs             # Step 类型
│   ├── phase.rs            # Phase 类型
│   ├── pipeline.rs         # Pipeline 和 Builder
│   ├── execution.rs        # 执行追踪
│   └── error.rs            # 错误类型
│
└── Cargo.toml
```

## 公开 API

```rust
// 错误
pub use error::PipelineError;

// 执行追踪
pub use execution::Execution;

// Handler
pub use handler::{BoxHandler, Handler};

// 结构
pub use phase::Phase;
pub use pipeline::{Pipeline, PipelineBuilder};
pub use step::Step;
```

## 依赖关系

```
orthic-pipeline
├── async-trait      # 异步 trait
├── tokio            # 异步运行时
└── orthic-common    # OrthicError
```

## 相关服务

| Crate | 说明 |
|-------|------|
| airlock-gateway | 使用 Pipeline 处理请求 |
