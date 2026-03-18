//! Enterprise hooks implementation.
//!
//! Implements the `Hooks` trait with full enterprise features:
//! - API key authentication
//! - Request signature verification (optional)
//! - Quota checking (RPM, TPM, TPD)
//! - Credit checking (Platform mode)
//! - Billing and usage recording
//! - Provider API key encryption/decryption
//!
//! ## Construction
//!
//! Use `EnterpriseHooksBuilder` for flexible construction:
//!
//! ```ignore
//! let hooks = EnterpriseHooksBuilder::new()
//!     .gateway_cache(cache)
//!     .quota(quota)
//!     .billing(billing)
//!     .encryption(encryption)
//!     .http_config(&http_config)
//!     .db_pool(pool)
//!     .build()?;
//! ```

mod forward;

use crate::audit::AuditLogger;
use crate::config::HttpClientConfig;
use crate::context_store::ContextStore;
use crate::core::{HookContext, Hooks, ProxyError, Usage};
use crate::forwarder::DynamicForwarder;
use crate::pipeline::{PipelineContext, PipelineProcessor};
use crate::quota::QuotaChecker;
use crate::sidecar::OptionalSidecar;
use crate::tools::ToolExecutor;
use async_trait::async_trait;
use bytes::Bytes;
use forward::ForwardService;
use orthic_common::OrthicError;
use orthic_providers::{ChatStream, ProviderError, UniversalRequest, UniversalResponse};
use orthic_providers::{ContentBlock, Role, UniversalMessage};
use orthic_storage::{
    encryption::EncryptionService, hash_key, BillingStore, GatewayCache, LmSessionChangeset,
    SessionMessageChangeset, SessionStore,
};
use orthic_telemetry::{
    debug_, info_, metrics,
    session::SessionContext,
    spans::{
        LifecycleSpanData, PipelineSpanData, RequestSpan, SpanContext as TelemetrySpanContext,
    },
    warn_,
};
use std::sync::Arc;
use tracing::Span;

/// Keys for storing enterprise context in HookContext extensions.
mod ext_keys {
    pub const API_KEY: &str = "api_key";
    pub const ROUTE_ID: &str = "route_id";
    pub const WORKSPACE_ID: &str = "workspace_id";
    pub const PROVIDER_ID: &str = "provider_id";
    pub const IS_BYOK: &str = "is_byok";
}

/// Convert LmSession to JSON response matching the console DTO shape.
fn session_to_json(s: &orthic_storage::LmSession) -> serde_json::Value {
    serde_json::json!({
        "id": s.id,
        "workspace_id": s.workspace_id,
        "model": s.model,
        "status": s.status,
        "current_turn": s.current_turn,
        "max_turns": s.max_turns,
        "last_response_id": s.last_response_id,
        "system_prompt": s.system_prompt,
        "metadata": s.metadata,
        "expires_at": s.expires_at,
        "managed_context": s.managed_context,
        "max_context_tokens": s.max_context_tokens,
        "total_input_tokens": s.total_input_tokens,
        "total_output_tokens": s.total_output_tokens,
        "total_cost_microcents": s.total_cost_microcents,
        "created_at": s.created_at,
        "updated_at": s.updated_at,
    })
}

/// Convert a stored SessionMessage to a UniversalMessage for history injection.
fn session_message_to_universal(msg: &orthic_storage::SessionMessage) -> Option<UniversalMessage> {
    let role = match msg.role.as_str() {
        "user" => Role::User,
        "assistant" => Role::Assistant,
        "system" => Role::System,
        _ => return None,
    };
    let content: Vec<ContentBlock> =
        match serde_json::from_value::<Vec<ContentBlock>>(msg.content.clone()) {
            Ok(c) if !c.is_empty() => c,
            Ok(_) => return None, // skip empty content to avoid provider 400 errors
            Err(e) => {
                warn_!(
                    session_id = %msg.session_id,
                    turn = msg.turn_index,
                    error = %e,
                    "failed to deserialize session message content, skipping"
                );
                return None;
            }
        };
    Some(UniversalMessage {
        role,
        content,
        name: msg.name.clone(),
        metadata: None,
    })
}

/// Key for [`SessionState`] in PipelineContext extensions.
const SESSION_STATE_KEY: &str = "session_state";

/// Typed session state passed from `before_forward` to `after_response`.
///
/// Consolidates scattered `pipeline_ctx.insert()` calls for session data
/// into a single typed value, providing compile-time access safety instead
/// of string-keyed lookups.
#[derive(Clone, Debug)]
struct SessionState {
    /// Active session ID.
    session_id: String,
    /// Turn index at request start.
    current_turn: i32,
    /// Whether Orthic manages conversation history.
    managed_context: bool,
    /// Original user messages to persist (before pipeline modifications).
    /// None when managed_context is false.
    new_user_messages: Option<Vec<UniversalMessage>>,
    /// Skip message storage (store=false).
    skip_storage: bool,
    /// Whether this session was auto-created (store=true, no explicit session).
    /// Only auto-created sessions are cleaned up on first-turn errors.
    auto_created: bool,
}

/// Enterprise hooks for orthic-core ProxyService.
///
/// Provides authentication, quota, billing, and audit capabilities.
/// Uses a high-performance context store with TTL-based cleanup.
pub struct EnterpriseHooks {
    processor: PipelineProcessor,
    forward: ForwardService,
    /// HTTP webhook executor for server-side tool execution.
    tool_executor: ToolExecutor,
    /// Session store for stateful conversation management.
    session_store: SessionStore,
    /// Cached config store for API key resolution (sessions, etc.).
    gateway_cache: Arc<GatewayCache>,
    /// Active request contexts with TTL-based expiration.
    contexts: Arc<ContextStore>,
}

impl EnterpriseHooks {
    /// Create new enterprise hooks with all required dependencies.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        gateway_cache: Arc<GatewayCache>,
        quota: QuotaChecker,
        billing: BillingStore,
        encryption: Arc<EncryptionService>,
        http_config: &HttpClientConfig,
        db_pool: orthic_storage::DbPool,
    ) -> Self {
        Self::with_sidecar(
            gateway_cache,
            quota,
            billing,
            encryption,
            http_config,
            db_pool,
            OptionalSidecar::disabled(),
        )
    }

    /// Create new enterprise hooks with Sidecar support.
    #[allow(clippy::too_many_arguments)]
    pub fn with_sidecar(
        gateway_cache: Arc<GatewayCache>,
        quota: QuotaChecker,
        billing: BillingStore,
        encryption: Arc<EncryptionService>,
        http_config: &HttpClientConfig,
        db_pool: orthic_storage::DbPool,
        sidecar: OptionalSidecar,
    ) -> Self {
        let contexts = Arc::new(ContextStore::new());
        contexts.start_cleanup_task();

        let forwarder = Arc::new(DynamicForwarder::with_config(http_config));
        let session_store = SessionStore::new(db_pool.clone());
        Self::start_session_expiry_task(session_store.clone());
        let audit_logger = Arc::new(AuditLogger::with_pool(db_pool));

        let processor = PipelineProcessor::with_cache(
            gateway_cache.clone(),
            quota.clone(),
            billing,
            audit_logger,
        );

        let forward = ForwardService::new(forwarder, quota, encryption, sidecar);
        let tool_executor = ToolExecutor::new();

        Self {
            processor,
            forward,
            tool_executor,
            session_store,
            gateway_cache,
            contexts,
        }
    }

    /// Get the DynamicForwarder for provider resolution.
    pub fn forwarder(&self) -> Arc<DynamicForwarder> {
        self.forward.forwarder()
    }

    /// Get context store metrics for monitoring.
    pub fn context_metrics(&self) -> crate::context_store::ContextStoreMetrics {
        self.contexts.metrics()
    }

    /// Get PipelineContext for a request (cloned from store).
    fn get_context(&self, logid: &str) -> Option<PipelineContext> {
        self.contexts.get(logid)
    }

    /// Store PipelineContext for a request.
    fn store_context(&self, logid: &str, ctx: PipelineContext) {
        self.contexts.insert(logid, ctx);
    }

    /// Remove PipelineContext for a request.
    fn remove_context(&self, logid: &str) -> Option<PipelineContext> {
        self.contexts.remove(logid)
    }

    /// Background task to expire stale sessions every 5 minutes.
    ///
    /// Archives sessions past their `expires_at` and deletes their messages.
    /// Sessions are already rejected at request time by `get_active()`, so
    /// this is purely a data cleanup operation.
    fn start_session_expiry_task(session_store: SessionStore) {
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(std::time::Duration::from_secs(300));
            interval.tick().await; // skip first immediate tick
            loop {
                interval.tick().await;
                match session_store.expire_stale(chrono::Utc::now()).await {
                    Ok(n) if n > 0 => {
                        info_!(expired = n, "session expiry: archived stale sessions");
                    }
                    Ok(_) => {}
                    Err(e) => {
                        warn_!(error = %e, "session expiry task failed");
                    }
                }
            }
        });
    }

    /// Resolve API key string → ApiKey entity via cached lookup.
    async fn resolve_api_key(&self, raw_key: &str) -> Result<orthic_storage::ApiKey, OrthicError> {
        let key_hash = hash_key(raw_key);
        self.gateway_cache
            .get_api_key_by_hash(&key_hash)
            .await
            .map_err(|_| OrthicError::unauthorized("invalid or expired API key"))
    }

    /// Validate session constraints and inject managed context history.
    ///
    /// Three scenarios:
    /// 1. Explicit session (X-Session-Id) — validate ownership, enforce max_turns,
    ///    inject system_prompt and history for managed-context sessions
    /// 2. `store: false` — flag to skip message persistence
    /// 3. `store: true` without session — auto-create managed-context session
    async fn prepare_session(
        &self,
        ctx: &mut HookContext,
        request: &mut UniversalRequest,
        pipeline_ctx: &PipelineContext,
        original_user_messages: Vec<UniversalMessage>,
    ) -> Result<(), OrthicError> {
        if let Some(session_id) = ctx.extensions.get("session_id") {
            let session = self
                .session_store
                .get_active(session_id)
                .await
                .map_err(|_| OrthicError::not_found("session not found or expired"))?;

            // Validate workspace ownership
            let auth = pipeline_ctx
                .auth()
                .ok_or_else(|| OrthicError::unauthorized("auth context required for session"))?;
            if session.workspace_id != auth.api_key.workspace_id {
                return Err(OrthicError::forbidden(
                    "session belongs to different workspace",
                ));
            }

            // Enforce max_turns
            if let Some(max) = session.max_turns {
                if session.current_turn >= max {
                    return Err(OrthicError::validation(
                        "session has reached max_turns limit",
                    ));
                }
            }

            // Inject system_prompt if request has none
            if request.system.is_none() {
                if let Some(ref prompt) = session.system_prompt {
                    request.system = Some(vec![ContentBlock::Text {
                        text: prompt.clone(),
                        cache_control: None,
                        annotations: None,
                    }]);
                }
            }

            // Chain previous_response_id from session state
            if request.previous_response_id.is_none() {
                request.previous_response_id = session.last_response_id.clone();
            }
            if let Some(ref prev) = request.previous_response_id {
                pipeline_ctx.insert("previous_response_id", prev.clone());
            }

            let mut new_msgs = None;

            // Managed context: load and inject conversation history
            if session.managed_context {
                new_msgs = Some(original_user_messages.clone());

                let is_responses = pipeline_ctx
                    .auth()
                    .map(|a| {
                        let pt = &a.provider.provider_type;
                        pt == "responses" || pt == "openai_responses"
                    })
                    .unwrap_or(false);

                if !is_responses {
                    // Chat/Anthropic/Gemini: load history and prepend to request
                    let history = match session.max_context_tokens {
                        Some(max_tok) if max_tok > 0 => {
                            self.session_store
                                .get_history_windowed(session_id, max_tok)
                                .await
                        }
                        _ => self.session_store.get_history(session_id, 1000).await,
                    };

                    match history {
                        Ok(msgs) if !msgs.is_empty() => {
                            let mut full: Vec<UniversalMessage> = msgs
                                .iter()
                                .filter_map(session_message_to_universal)
                                .collect();
                            full.append(&mut request.messages);
                            request.messages = full;
                            request.previous_response_id = None;

                            debug_!(
                                logid = %ctx.logid,
                                session_id = %session_id,
                                history_count = request.messages.len(),
                                "managed context: injected history"
                            );
                        }
                        Ok(_) => {} // first turn, no history
                        Err(e) => {
                            warn_!(
                                logid = %ctx.logid,
                                error = %e,
                                "failed to load session history"
                            );
                        }
                    }
                }
            }

            pipeline_ctx.insert(
                SESSION_STATE_KEY,
                SessionState {
                    session_id: session_id.to_string(),
                    current_turn: session.current_turn,
                    managed_context: session.managed_context,
                    new_user_messages: new_msgs,
                    skip_storage: false,
                    auto_created: false,
                },
            );

            debug_!(
                logid = %ctx.logid,
                session_id = %session_id,
                current_turn = session.current_turn,
                "session validated and context injected"
            );
        }

        // Handle `store` field
        if let Some(false) = request.store {
            if let Some(mut state) = pipeline_ctx.get::<SessionState>(SESSION_STATE_KEY) {
                state.skip_storage = true;
                pipeline_ctx.insert(SESSION_STATE_KEY, state);
            }
        } else if request.store == Some(true)
            && request.session_id.is_none()
            && ctx.extensions.get("session_id").is_none()
        {
            // Auto-create managed-context session when store=true and no session
            if let Some(auth) = pipeline_ctx.auth() {
                let id = format!("sess_{}", uuid::Uuid::new_v4());
                let default_ttl = chrono::Utc::now() + chrono::Duration::hours(24);
                let cs = LmSessionChangeset::new()
                    .id(&id)
                    .workspace_id(&auth.api_key.workspace_id)
                    .organization_id(&auth.api_key.organization_id)
                    .api_key_id(Some(auth.api_key.id.clone()))
                    .status("active")
                    .model(Some(request.model.clone()))
                    .managed_context(true)
                    .expires_at(Some(default_ttl));

                match self.session_store.create(cs).await {
                    Ok(session) => {
                        pipeline_ctx.insert(
                            SESSION_STATE_KEY,
                            SessionState {
                                session_id: id.clone(),
                                current_turn: session.current_turn,
                                managed_context: true,
                                new_user_messages: Some(original_user_messages),
                                skip_storage: false,
                                auto_created: true,
                            },
                        );
                        ctx.extensions.insert("session_id", id);
                        debug_!(
                            logid = %ctx.logid,
                            "store=true: auto-created managed session"
                        );
                    }
                    Err(e) => {
                        warn_!(
                            logid = %ctx.logid,
                            error = %e,
                            "store=true: failed to auto-create session"
                        );
                    }
                }
            }
        }

        Ok(())
    }

    /// Store user/assistant messages and update session turn + token stats.
    ///
    /// Uses a single database transaction via `finalize_turn` for atomicity.
    /// Called from `after_response` when a managed-context session is active
    /// and storage is not skipped.
    async fn finalize_session(
        &self,
        logid: &str,
        ctx: &HookContext,
        state: &SessionState,
        pipeline_ctx: &PipelineContext,
        usage: &Usage,
    ) {
        let output_tok = usage.output_tokens.max(0);
        let mut changesets = Vec::new();

        // Collect user messages, merging same-role messages within the turn
        // to respect UNIQUE(session_id, turn_index, role) constraint.
        if let Some(ref user_msgs) = state.new_user_messages {
            let mut by_role: std::collections::HashMap<&str, (Vec<ContentBlock>, Option<String>)> =
                std::collections::HashMap::new();
            for msg in user_msgs {
                let role_str = match msg.role {
                    Role::User | Role::Tool => "user",
                    Role::System => "system",
                    Role::Assistant => "assistant",
                };
                let entry = by_role.entry(role_str).or_default();
                entry.0.extend(msg.content.clone());
                if entry.1.is_none() {
                    entry.1.clone_from(&msg.name);
                }
            }
            for (role_str, (blocks, name)) in &by_role {
                let content_json = serde_json::to_value(blocks).unwrap_or(serde_json::json!([]));
                changesets.push(
                    SessionMessageChangeset::new()
                        .session_id(&state.session_id)
                        .turn_index(state.current_turn)
                        .role(*role_str)
                        .content(content_json)
                        .name(name.clone()),
                );
            }
        }

        // Collect assistant response with token_count = output_tokens
        if let Some(content_str) = ctx.extensions.get("response_content_blocks") {
            match serde_json::from_str::<serde_json::Value>(content_str) {
                Ok(content_json) => {
                    changesets.push(
                        SessionMessageChangeset::new()
                            .session_id(&state.session_id)
                            .turn_index(state.current_turn)
                            .role("assistant")
                            .content(content_json)
                            .token_count(Some(output_tok)),
                    );
                }
                Err(e) => {
                    warn_!(
                        logid = %logid,
                        session_id = %state.session_id,
                        error = %e,
                        "failed to parse response content, skipping assistant message storage"
                    );
                }
            }
        }

        // Execute all inserts + turn increment in a single transaction
        let (provider_cost, service_fee) = pipeline_ctx.cost();
        let cost = (provider_cost + service_fee).max(0);
        let response_id = pipeline_ctx
            .get::<String>("response_id")
            .unwrap_or_else(|| logid.to_string());
        if let Err(e) = self
            .session_store
            .finalize_turn(
                changesets,
                &state.session_id,
                &response_id,
                usage.input_tokens as i64,
                usage.output_tokens as i64,
                cost,
            )
            .await
        {
            warn_!(
                logid = %logid,
                session_id = %state.session_id,
                error = %e,
                "failed to finalize session turn"
            );
        }
    }
}

/// Get the actual model and provider type from pipeline context, falling back to auth defaults.
///
/// When provider fallback occurs, the actual provider/model differ from the
/// originally configured ones. Pipeline stores the real values as extensions.
fn resolve_model_provider(
    pipeline_ctx: &PipelineContext,
    auth: &crate::RouteAuthContext,
) -> (String, String) {
    let model = pipeline_ctx
        .get::<String>("actual_model")
        .unwrap_or_else(|| auth.target.model.clone());
    let provider_type = pipeline_ctx
        .get::<String>("actual_provider_type")
        .unwrap_or_else(|| auth.provider.provider_type.clone());
    (model, provider_type)
}

/// Emit OTLP spans for handler/lifecycle timing when OTel is initialized.
///
/// Creates a parent request span following GenAI semantic conventions, then
/// emits child spans for each pipeline handler and lifecycle phase. This
/// gives Jaeger/Tempo users a full span hierarchy for each LLM request.
fn emit_otel_spans(pipeline_ctx: &PipelineContext, usage: &Usage) {
    use std::time::{Duration, SystemTime};

    let auth = match pipeline_ctx.auth() {
        Some(a) => a,
        None => return,
    };

    let (model, provider_type) = resolve_model_provider(pipeline_ctx, auth);

    let span_ctx = TelemetrySpanContext::new(&provider_type, &model)
        .with_route(&auth.route.id, Some(&auth.route.name))
        .with_api_key(&auth.api_key.id)
        .with_workspace(
            &auth.api_key.workspace_id,
            Some(&auth.api_key.organization_id),
        )
        .with_streaming(pipeline_ctx.is_stream())
        .with_synthetic(pipeline_ctx.is_synthetic())
        .with_session(
            pipeline_ctx.get::<String>("session_id").as_deref(),
            pipeline_ctx.get::<String>("trace_id").as_deref(),
            pipeline_ctx.get::<String>("parent_span_id").as_deref(),
        );

    let mut span = RequestSpan::start(&span_ctx);
    span.set_tokens(usage.input_tokens, usage.output_tokens);

    let (provider_cost, service_fee) = pipeline_ctx.cost();
    span.set_cost((provider_cost + service_fee) as f64 / 1_000_000.0);

    let fallback_used = pipeline_ctx.get::<String>("original_provider_id").is_some();
    span.set_fallback_used(fallback_used);

    // Reconstruct request start time from elapsed duration
    let elapsed_ms = pipeline_ctx.elapsed_ms() as u64;
    let request_start = SystemTime::now() - Duration::from_millis(elapsed_ms);

    // Emit handler timing child spans
    if let Some(timings) = pipeline_ctx.get::<serde_json::Value>("handler_timings") {
        let span_data = extract_pipeline_spans(&timings);
        span.emit_handler_spans(&span_data, request_start);
    }

    // Emit lifecycle phase child spans
    let lifecycle_data = LifecycleSpanData {
        pipeline_ms: pipeline_ctx.get::<u64>("pipeline_ms"),
        provider_request_ms: pipeline_ctx.get::<u64>("provider_request_ms"),
        post_response_ms: pipeline_ctx.get::<u64>("post_response_ms"),
    };
    span.emit_lifecycle_spans(&lifecycle_data, request_start);

    span.end();
}

/// Convert handler timing JSON to PipelineSpanData.
fn extract_pipeline_spans(timings: &serde_json::Value) -> Vec<PipelineSpanData> {
    timings
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|t| {
                    Some(PipelineSpanData {
                        phase: t["phase"].as_str()?.to_string(),
                        step: t["step"].as_str()?.to_string(),
                        handler: t["handler"].as_str()?.to_string(),
                        duration_us: t["duration_us"].as_u64()?,
                        status: t["status"].as_str()?.to_string(),
                        parallel: t["parallel"].as_bool().unwrap_or(false),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

#[async_trait]
impl Hooks for EnterpriseHooks {
    /// Called when a request is received.
    async fn on_request(&self, ctx: &mut HookContext) -> Result<(), OrthicError> {
        let api_key = ctx
            .extensions
            .get(ext_keys::API_KEY)
            .ok_or_else(|| OrthicError::unauthorized("API key not provided"))?
            .to_string();

        debug_!(
            logid = %ctx.logid,
            model = %ctx.model,
            "enterprise on_request: initializing context"
        );

        let pipeline_ctx = PipelineContext::new(ctx.logid.clone());
        pipeline_ctx.set_api_key(api_key);

        // Extract client IP for rate limiting
        if let Some(client_ip) = ctx.extensions.get("client_ip") {
            pipeline_ctx.insert("client_ip", client_ip.to_string());
        }

        // Extract session tracking headers
        let mut session = SessionContext::new();
        if let Some(session_id) = ctx.extensions.get("session_id") {
            session = session.with_session_id(session_id);
            pipeline_ctx.insert("session_id", session_id.to_string());
        }
        if let Some(trace_id) = ctx.extensions.get("trace_id") {
            session = session.with_trace_id(trace_id);
            pipeline_ctx.insert("trace_id", trace_id.to_string());
        }
        if let Some(parent_span_id) = ctx.extensions.get("parent_span_id") {
            session = session.with_parent_span_id(parent_span_id);
            pipeline_ctx.insert("parent_span_id", parent_span_id.to_string());
        }

        // Generate and store response ID
        let response_id = format!("resp_{}", uuid::Uuid::new_v4());
        pipeline_ctx.insert("response_id", response_id.clone());
        ctx.extensions.insert("response_id", response_id);

        // Generate and store span ID
        let span_id = session.generate_span_id();
        pipeline_ctx.insert("span_id", span_id.clone());
        pipeline_ctx.insert("span_index", session.span_index);
        ctx.extensions.insert("span_id", span_id.clone());
        Span::current().record("span_id", &span_id);

        if session.has_session() {
            debug_!(
                logid = %ctx.logid,
                session_id = ?session.session_id(),
                trace_id = ?session.trace_id(),
                span_id = ?session.span_id(),
                "session tracking enabled"
            );
        }

        // Extract cache control headers
        if let Some(enabled) = ctx.extensions.get("cache_enabled") {
            if enabled == "true" {
                let cache_read = ctx
                    .extensions
                    .get("cache_read")
                    .map(|s| s != "false")
                    .unwrap_or(true);
                pipeline_ctx.insert("cache_read_enabled", cache_read);

                let cache_save = ctx
                    .extensions
                    .get("cache_save")
                    .map(|s| s != "false")
                    .unwrap_or(true);
                pipeline_ctx.insert("cache_save_enabled", cache_save);

                if let Some(seed) = ctx.extensions.get("cache_seed") {
                    pipeline_ctx.insert("cache_seed", seed.to_string());
                }

                debug_!(
                    logid = %ctx.logid,
                    cache_read = cache_read,
                    cache_save = cache_save,
                    "cache control headers extracted"
                );
            }
        }

        // Extract custom metadata from headers (X-Orthic-Meta-*)
        if let Some(metadata_str) = ctx.extensions.get("metadata") {
            match serde_json::from_str::<serde_json::Value>(metadata_str) {
                Ok(metadata) => {
                    pipeline_ctx.insert("metadata", metadata);
                    debug_!(logid = %ctx.logid, "custom metadata extracted from headers");
                }
                Err(e) => {
                    warn_!(logid = %ctx.logid, error = %e, "failed to parse metadata JSON, skipping");
                }
            }
        }

        // Extract W3C traceparent for distributed tracing
        if let Some(trace_id) = ctx.extensions.get("w3c_trace_id") {
            pipeline_ctx.insert("w3c_trace_id", trace_id.to_string());
        }
        if let Some(parent_span_id) = ctx.extensions.get("w3c_parent_span_id") {
            pipeline_ctx.insert("w3c_parent_span_id", parent_span_id.to_string());
        }

        // Extract signature headers for verification
        if let Some(signature) = ctx.extensions.get("sig_signature") {
            pipeline_ctx.insert("sig_signature", signature.to_string());

            if let Some(method) = ctx.extensions.get("sig_method") {
                pipeline_ctx.insert("sig_method", method.to_string());
            }
            if let Some(path) = ctx.extensions.get("sig_path") {
                pipeline_ctx.insert("sig_path", path.to_string());
            }
            if let Some(timestamp) = ctx.extensions.get("sig_timestamp") {
                pipeline_ctx.insert("sig_timestamp", timestamp.to_string());
            }
            if let Some(nonce) = ctx.extensions.get("sig_nonce") {
                pipeline_ctx.insert("sig_nonce", nonce.to_string());
            }
            if let Some(body_hash_hex) = ctx.extensions.get("sig_body_hash") {
                if let Ok(body_hash) = hex::decode(body_hash_hex) {
                    pipeline_ctx.insert("sig_body_hash", body_hash);
                }
            }

            debug_!(
                logid = %ctx.logid,
                "signature headers extracted for verification"
            );
        }

        self.store_context(&ctx.logid, pipeline_ctx);

        info_!(
            logid = %ctx.logid,
            "enterprise on_request: context initialized"
        );

        Ok(())
    }

    /// Called before forwarding the request to the provider.
    async fn before_forward(
        &self,
        ctx: &mut HookContext,
        request: &mut UniversalRequest,
    ) -> Result<(), OrthicError> {
        let pipeline_ctx = self
            .get_context(&ctx.logid)
            .ok_or_else(|| OrthicError::internal("request context not found"))?;

        pipeline_ctx.set_request(request.clone());

        debug_!(
            logid = %ctx.logid,
            model = %request.model,
            "enterprise before_forward: executing unified DAG pipeline"
        );

        let pipeline_t0 = std::time::Instant::now();
        self.processor.run(&pipeline_ctx).await?;
        pipeline_ctx.insert("pipeline_ms", pipeline_t0.elapsed().as_millis() as u64);

        // Store context in HookContext extensions
        if let Some(auth) = pipeline_ctx.auth() {
            ctx.extensions
                .insert(ext_keys::ROUTE_ID, auth.route.id.clone());
            ctx.extensions
                .insert(ext_keys::WORKSPACE_ID, auth.api_key.workspace_id.clone());

            // Expose route-level conversion policy for service.rs fallback
            // (used when no X-Orthic-Conversion-Policy header is present)
            if let Some(ref policy) = auth.parsed_config.conversion_policy {
                ctx.extensions
                    .insert("route_conversion_policy", policy.clone());
            }

            // Use actual_provider_id if fallback occurred, otherwise use original auth provider
            let provider_id = pipeline_ctx
                .get::<String>("actual_provider_id")
                .unwrap_or_else(|| auth.provider.id.clone());
            ctx.extensions.insert(ext_keys::PROVIDER_ID, provider_id);

            // BYOK status should also reflect actual provider after fallback
            let is_byok =
                if let Some(actual_type) = pipeline_ctx.get::<String>("actual_provider_type") {
                    // Fallback occurred - check actual provider type
                    // Note: We don't have actual provider.source, so we infer from type
                    // This is a simplification - ideally we'd store actual_provider_source
                    actual_type.starts_with("byok_")
                } else {
                    auth.provider.source == "byok"
                };
            ctx.extensions
                .insert(ext_keys::IS_BYOK, is_byok.to_string());
        }

        // Store fallback info if a quota-triggered fallback occurred
        // original_provider_id is set when the original provider was rate-limited
        // and we switched to a fallback provider (route stays the same)
        if let Some(original_provider) = pipeline_ctx.get::<String>("original_provider_id") {
            ctx.extensions.insert("fallback_from", original_provider);
        }

        // Store cache status
        if pipeline_ctx.get::<bool>("cache_hit").unwrap_or(false) {
            ctx.extensions.insert("cache_hit", "true".to_string());
            if let Some(key) = pipeline_ctx.get::<String>("cache_key") {
                ctx.extensions.insert("cache_key", key);
            }
            if let Some(cached_at) = pipeline_ctx.get::<i64>("cached_at") {
                let age = chrono::Utc::now().timestamp() - cached_at;
                ctx.extensions.insert("cache_age", age.to_string());
            }
        }

        // Capture original user messages before pipeline modifications.
        // These are stored in session_messages to preserve the client's
        // actual input, not pipeline-modified versions.
        let original_user_messages = request.messages.clone();

        // Apply modified messages from pipeline handlers before session
        // history injection, so history is prepended to modified messages.
        if let Some(modified_messages) =
            pipeline_ctx.get::<Vec<orthic_providers::UniversalMessage>>("modified_messages")
        {
            debug_!(
                logid = %ctx.logid,
                original_count = request.messages.len(),
                modified_count = modified_messages.len(),
                "applying modified messages from pipeline"
            );
            request.messages = modified_messages;
        }

        // Session validation, history injection, store=true handling
        self.prepare_session(ctx, request, &pipeline_ctx, original_user_messages)
            .await?;

        // Apply fallback model if needed
        if let Some(fallback_model) = pipeline_ctx.get::<String>("fallback_model") {
            debug_!(
                logid = %ctx.logid,
                original_model = %request.model,
                fallback_model = %fallback_model,
                "applying fallback model from token limit handler"
            );
            ctx.extensions.insert("fallback_model", fallback_model);
        }

        // Update request with actual model name
        let actual_model = self.processor.model(&pipeline_ctx);
        request.model = actual_model.to_string();

        // Log GenAI context for observability
        // Note: tracing span.record() requires pre-declared fields, so we use structured logging.
        // For OpenTelemetry GenAI semantic conventions, spans are created via RequestSpan in telemetry crate.
        if let Some(auth) = pipeline_ctx.auth() {
            let (model, provider_type) = resolve_model_provider(&pipeline_ctx, auth);

            debug_!(
                logid = %ctx.logid,
                model = %model,
                provider = %provider_type,
                route_id = %auth.route.id,
                api_key_id = %auth.api_key.id,
                workspace_id = %auth.api_key.workspace_id,
                streaming = pipeline_ctx.is_stream(),
                synthetic = pipeline_ctx.is_synthetic(),
                "GenAI request context"
            );
        }

        self.store_context(&ctx.logid, pipeline_ctx);

        info_!(
            logid = %ctx.logid,
            model = %request.model,
            "enterprise before_forward: DAG pipeline completed"
        );

        Ok(())
    }

    /// Called for each chunk in a streaming response.
    async fn on_stream_chunk(&self, ctx: &HookContext, chunk: &Bytes) -> Result<(), OrthicError> {
        self.contexts.touch(&ctx.logid);

        let pipeline_ctx = match self.get_context(&ctx.logid) {
            Some(c) => c,
            None => return Ok(()),
        };

        let chunk_str = match std::str::from_utf8(chunk) {
            Ok(s) => s,
            Err(_) => return Ok(()),
        };

        for line in chunk_str.lines() {
            if let Some(json_str) = line.strip_prefix("data: ") {
                if json_str == "[DONE]" {
                    continue;
                }

                if let Ok(json) = serde_json::from_str::<serde_json::Value>(json_str) {
                    if let Some(content) = json
                        .get("choices")
                        .and_then(|c| c.get(0))
                        .and_then(|c| c.get("delta"))
                        .and_then(|d| d.get("content"))
                        .and_then(|c| c.as_str())
                    {
                        if let Err(e) = self
                            .processor
                            .process_stream_chunk(&pipeline_ctx, content)
                            .await
                        {
                            warn_!(
                                logid = %ctx.logid,
                                error = %e,
                                "stream chunk blocked by guardrail"
                            );
                            return Err(e);
                        }
                    }
                }
            }
        }

        self.store_context(&ctx.logid, pipeline_ctx);
        Ok(())
    }

    /// Called after the response completes successfully.
    async fn after_response(
        &self,
        ctx: &mut HookContext,
        usage: &Usage,
    ) -> Result<(), OrthicError> {
        let pipeline_ctx = match self.remove_context(&ctx.logid) {
            Some(c) => c,
            None => {
                warn_!(logid = %ctx.logid, "context not found in after_response");
                return Ok(());
            }
        };

        debug_!(
            logid = %ctx.logid,
            input_tokens = usage.input_tokens,
            output_tokens = usage.output_tokens,
            "enterprise after_response: recording usage"
        );

        // Store cache token counts
        if let Some(cached) = usage.cached_input_tokens {
            pipeline_ctx.insert("cached_input_tokens", cached);
        }
        if let Some(write) = usage.cache_write_tokens {
            pipeline_ctx.insert("cache_write_tokens", write);
        }

        if let Err(e) = self
            .processor
            .record(&pipeline_ctx, usage.input_tokens, usage.output_tokens)
            .await
        {
            warn_!(error = %e, "failed to record usage");
        }

        // Session turn management and message storage
        if let Some(state) = pipeline_ctx.get::<SessionState>(SESSION_STATE_KEY) {
            if state.managed_context && !state.skip_storage {
                self.finalize_session(&ctx.logid, ctx, &state, &pipeline_ctx, usage)
                    .await;
            } else {
                // Non-managed OR store=false: increment turn without storing messages.
                // Always increment to enforce max_turns even when storage is skipped.
                let response_id = pipeline_ctx
                    .get::<String>("response_id")
                    .unwrap_or_else(|| ctx.logid.clone());
                if let Err(e) = self
                    .session_store
                    .increment_turn(&state.session_id, &response_id)
                    .await
                {
                    warn_!(
                        logid = %ctx.logid,
                        session_id = %state.session_id,
                        error = %e,
                        "failed to increment session turn"
                    );
                }
            }

            // Expose session info for response injection
            ctx.extensions
                .insert("session_id", state.session_id.clone());
            ctx.extensions
                .insert("session_turn", (state.current_turn + 1).to_string());
            ctx.extensions
                .insert("session_status", "active".to_string());
        }

        // Copy response content from HookContext into PipelineContext for audit
        let response_content: Option<String> = ctx
            .extensions
            .get("response_content_blocks")
            .map(|s| s.to_string());
        if let Some(content) = response_content {
            pipeline_ctx.insert("response_content_blocks", content);
        }

        let post_t0 = std::time::Instant::now();
        if let Err(e) = self.processor.finalize(&pipeline_ctx, "success").await {
            warn_!(error = %e, "billing finalization failed");
        }
        pipeline_ctx.insert("post_response_ms", post_t0.elapsed().as_millis() as u64);

        // Expose cost breakdown for response injection (microcents → USD)
        let (provider_cost_mc, service_fee_mc) = pipeline_ctx.cost();
        let total_mc = (provider_cost_mc + service_fee_mc).max(0) as f64;
        if total_mc > 0.0 {
            let total_usd = total_mc / 1_000_000.0;
            let provider_cost_usd = provider_cost_mc.max(0) as f64 / 1_000_000.0;
            let service_fee_usd = service_fee_mc.max(0) as f64 / 1_000_000.0;
            let cost = orthic_providers::CostBreakdown {
                total_usd,
                provider_cost_usd,
                service_fee_usd,
                ..Default::default()
            };
            if let Ok(json) = serde_json::to_string(&cost) {
                ctx.extensions.insert("cost_breakdown", json);
            }
        }

        // Assemble lifecycle timing for audit
        {
            let mut lifecycle = serde_json::json!({
                "total_ms": pipeline_ctx.elapsed_ms() as u64,
            });
            if let Some(obj) = lifecycle.as_object_mut() {
                if let Some(v) = pipeline_ctx.get::<u64>("pipeline_ms") {
                    obj.insert("pipeline_ms".into(), v.into());
                }
                if let Some(v) = pipeline_ctx.get::<u64>("provider_request_ms") {
                    obj.insert("provider_request_ms".into(), v.into());
                }
                if let Some(v) = pipeline_ctx.get::<u64>("post_response_ms") {
                    obj.insert("post_response_ms".into(), v.into());
                }
            }
            pipeline_ctx.insert("lifecycle", lifecycle);
        }

        // Record success metrics
        if let Some(auth) = pipeline_ctx.auth() {
            let duration_seconds = pipeline_ctx.elapsed_ms() as f64 / 1000.0;
            let streaming = ctx.extensions.get("streaming") == Some("true");
            // Get actual cost from PipelineContext (set by BillingHandler)
            // Use max(0) to prevent negative values from wrapping to large unsigned values
            let (provider_cost, service_fee) = pipeline_ctx.cost();
            let cost_micro_cents = (provider_cost + service_fee).max(0) as u64;

            let (model, provider_type) = resolve_model_provider(&pipeline_ctx, auth);

            // Feed smart routing metrics tracker
            self.processor.provider_metrics().record_success(
                &provider_type,
                &model,
                pipeline_ctx.elapsed_ms() as u64,
                cost_micro_cents as i64,
                usage.input_tokens + usage.output_tokens,
            );

            let end_user = ctx.extensions.get("end_user").unwrap_or_default();
            metrics::record_success(
                &auth.api_key.organization_id,
                &auth.api_key.workspace_id,
                &auth.route.id,
                &auth.api_key.id,
                &provider_type,
                &model,
                streaming,
                duration_seconds,
                usage.input_tokens as u32,
                usage.output_tokens as u32,
                cost_micro_cents,
                &end_user,
            );

            // MEDIUM-006 fix: Only decrement active_requests if we actually forwarded to provider
            // Cache hits return early in forward.rs BEFORE inc_active_requests is called,
            // so we must skip dec_active_requests to keep the counter balanced.
            let is_cache_hit = ctx.extensions.get("cache_hit") == Some("true");
            if !is_cache_hit {
                // NOTE: Use ORIGINAL provider type for dec_active_requests, not actual_provider_type
                // This is because inc_active_requests (in forward.rs) uses auth.provider.provider_type
                // and these must match for the counter to balance correctly
                metrics::dec_active_requests(
                    &auth.api_key.organization_id,
                    &auth.api_key.workspace_id,
                    &auth.provider.provider_type,
                );
            }
        }

        // Log GenAI usage for observability
        // Note: tracing span.record() requires pre-declared fields. Using structured logging instead.
        {
            let (provider_cost, service_fee) = pipeline_ctx.cost();
            let total_cost_usd = (provider_cost + service_fee) as f64 / 1_000_000.0;
            // Fallback is at provider level, not route level
            let fallback_used = pipeline_ctx.get::<String>("original_provider_id").is_some();

            debug_!(
                logid = %ctx.logid,
                input_tokens = usage.input_tokens,
                output_tokens = usage.output_tokens,
                total_tokens = usage.input_tokens + usage.output_tokens,
                cost_usd = %total_cost_usd,
                fallback_used = fallback_used,
                "GenAI response metrics"
            );
        }

        // Emit OTLP spans for handler timing visibility in Jaeger/Tempo
        emit_otel_spans(&pipeline_ctx, usage);

        info_!(
            logid = %ctx.logid,
            input_tokens = usage.input_tokens,
            output_tokens = usage.output_tokens,
            "enterprise after_response: completed"
        );

        Ok(())
    }

    /// Called when an error occurs during request processing.
    async fn on_error(&self, ctx: &HookContext, error: &ProxyError) {
        let (error_code, error_type, is_client_error) = match error {
            ProxyError::Hook(e) => {
                let code = e.error_code().to_string();
                let is_client = e.status().is_client_error();
                let err_type = if is_client { "client" } else { "server" };
                (code, err_type, is_client)
            }
            ProxyError::Provider(msg) => {
                let err_type = if msg.contains("rate") || msg.contains("429") {
                    "rate_limit"
                } else if msg.contains("auth") || msg.contains("401") || msg.contains("403") {
                    "auth"
                } else if msg.contains("timeout") {
                    "timeout"
                } else {
                    "provider"
                };
                ("8880004".to_string(), err_type, false)
            }
            ProxyError::Internal(_) => ("8880001".to_string(), "internal", false),
        };

        debug_!(
            logid = %ctx.logid,
            error_code = %error_code,
            error_type = error_type,
            is_client_error = is_client_error,
            "enterprise on_error: handling error"
        );

        if let Some(pipeline_ctx) = self.remove_context(&ctx.logid) {
            // Clean up auto-created sessions that never completed a turn.
            // Only auto-created sessions (from store=true) are eligible —
            // explicit user-created sessions must not be deleted on error.
            // Uses conditional delete (current_turn = 0) as defense-in-depth
            // against race conditions where a concurrent request already succeeded.
            if let Some(state) = pipeline_ctx.get::<SessionState>(SESSION_STATE_KEY) {
                if state.auto_created && state.current_turn == 0 {
                    let _ = self.session_store.delete_if_unused(&state.session_id).await;
                    debug_!(
                        logid = %ctx.logid,
                        session_id = %state.session_id,
                        "cleaned up unused auto-created session after error"
                    );
                }
            }

            if let Some(auth) = pipeline_ctx.auth() {
                let duration_seconds = pipeline_ctx.elapsed_ms() as f64 / 1000.0;
                let streaming = ctx.extensions.get("streaming") == Some("true");

                let status_code: u16 = match error_type {
                    "rate_limit" => 429,
                    "auth" => 401,
                    "timeout" => 504,
                    "client" => 400,
                    _ => 500,
                };

                let (model, provider_type) = resolve_model_provider(&pipeline_ctx, auth);

                // Feed smart routing metrics tracker with failure data
                self.processor.provider_metrics().record_failure(
                    &provider_type,
                    &model,
                    pipeline_ctx.elapsed_ms() as u64,
                );

                let end_user = ctx.extensions.get("end_user").unwrap_or_default();
                metrics::record_error(
                    &auth.api_key.organization_id,
                    &auth.api_key.workspace_id,
                    &auth.route.id,
                    &auth.api_key.id,
                    &provider_type,
                    &model,
                    streaming,
                    duration_seconds,
                    error_type,
                    status_code,
                    &end_user,
                );

                // MEDIUM-006 fix: Only decrement active_requests if we actually forwarded to provider
                // Cache hits return early in forward.rs BEFORE inc_active_requests is called,
                // so we must skip dec_active_requests to keep the counter balanced.
                // Note: In on_error, cache_hit is less likely but we check for consistency.
                let is_cache_hit = ctx.extensions.get("cache_hit") == Some("true");
                if !is_cache_hit {
                    // NOTE: Use ORIGINAL provider type for dec_active_requests, not actual_provider_type
                    // This is because inc_active_requests (in forward.rs) uses auth.provider.provider_type
                    // and these must match for the counter to balance correctly
                    metrics::dec_active_requests(
                        &auth.api_key.organization_id,
                        &auth.api_key.workspace_id,
                        &auth.provider.provider_type,
                    );
                }

                if let Some(stream_content) = pipeline_ctx.get::<String>("stream_content") {
                    if !stream_content.is_empty() {
                        debug_!(
                            logid = %ctx.logid,
                            content_len = stream_content.len(),
                            "stream error: accumulated content before failure"
                        );
                    }
                }

                let log_enabled = auth
                    .parsed_config
                    .logging
                    .as_ref()
                    .is_none_or(|l| l.enabled.unwrap_or(true));
                if log_enabled {
                    info_!(
                        logid = %ctx.logid,
                        route_id = %auth.route.id,
                        provider = %provider_type,
                        model = %model,
                        error_code = %error_code,
                        error_type = error_type,
                        latency_ms = pipeline_ctx.elapsed_ms(),
                        "request failed"
                    );
                }
            }

            self.processor.on_error(&pipeline_ctx, &error_code).await;
        }

        warn_!(
            logid = %ctx.logid,
            error = %error,
            error_type = error_type,
            "enterprise on_error: completed"
        );
    }

    /// Forward non-streaming requests.
    ///
    /// When the route has server-side tool execution enabled, wraps the
    /// forwarding in a tool loop that iteratively executes ToolUse blocks
    /// and re-submits until the LLM returns a final response.
    async fn forward_chat(
        &self,
        ctx: &HookContext,
        request: &UniversalRequest,
    ) -> Option<Result<UniversalResponse, ProviderError>> {
        let pipeline_ctx = self.get_context(&ctx.logid)?;

        // Check if route has server-side tool execution enabled
        let tool_config = pipeline_ctx
            .auth()
            .and_then(|auth| auth.parsed_config.tools.as_ref())
            .filter(|tc| tc.enabled.unwrap_or(false))
            .cloned();

        if let Some(ref tool_config) = tool_config {
            debug_!(
                logid = %ctx.logid,
                max_iterations = tool_config.effective_max_iterations(),
                "forward_chat: tool execution enabled, entering tool loop"
            );

            let builtin_config = tool_config.builtin.as_ref();

            let forward = &self.forward;
            let logid = &ctx.logid;
            let pctx = &pipeline_ctx;

            let result = crate::tools::run_tool_loop(
                |req| async move {
                    forward.forward_chat(logid, pctx, &req).await.unwrap_or(Err(
                        ProviderError::Request("auth context unavailable".into()),
                    ))
                },
                request.clone(),
                tool_config,
                &self.tool_executor,
                builtin_config,
            )
            .await;

            // Store tool loop metrics in pipeline context for audit
            if let Ok((_, ref metrics)) = result {
                if metrics.iterations > 0 {
                    pipeline_ctx.insert("tool_iterations", metrics.iterations);
                    pipeline_ctx.insert("tool_calls_count", metrics.total_tool_calls);
                    pipeline_ctx.insert("tool_errors_count", metrics.tool_errors);
                    pipeline_ctx.insert("tool_latency_ms", metrics.total_tool_latency_ms);

                    info_!(
                        logid = %ctx.logid,
                        iterations = metrics.iterations,
                        tool_calls = metrics.total_tool_calls,
                        tool_errors = metrics.tool_errors,
                        tool_latency_ms = metrics.total_tool_latency_ms,
                        "tool loop completed"
                    );
                }
            }

            // Persist context so after_response can read tool metrics
            self.store_context(&ctx.logid, pipeline_ctx);

            Some(result.map(|(resp, _)| resp))
        } else {
            // Direct forwarding (existing path, no tool execution)
            self.forward
                .forward_chat(&ctx.logid, &pipeline_ctx, request)
                .await
        }
    }

    /// Forward streaming requests.
    async fn forward_chat_stream(
        &self,
        ctx: &HookContext,
        request: &UniversalRequest,
    ) -> Option<Result<ChatStream, ProviderError>> {
        let pipeline_ctx = self.get_context(&ctx.logid)?;
        self.forward
            .forward_chat_stream(&ctx.logid, &pipeline_ctx, request)
            .await
    }

    // ── Session management ──

    async fn session_create(
        &self,
        api_key: &str,
        body: &[u8],
    ) -> Result<serde_json::Value, OrthicError> {
        let ak = self.resolve_api_key(api_key).await?;

        #[derive(serde::Deserialize)]
        struct Req {
            model: Option<String>,
            system_prompt: Option<String>,
            max_turns: Option<i32>,
            metadata: Option<serde_json::Value>,
            expires_in_seconds: Option<i64>,
            #[serde(default)]
            managed_context: Option<bool>,
            max_context_tokens: Option<i32>,
        }

        let mut req: Req = serde_json::from_slice(body)
            .map_err(|e| OrthicError::invalid_param(format!("invalid session body: {e}")))?;

        let id = format!("sess_{}", uuid::Uuid::new_v4());
        if let Some(ref mut secs) = req.expires_in_seconds {
            if *secs <= 0 {
                return Err(OrthicError::invalid_param(
                    "expires_in_seconds must be positive",
                ));
            }
            // Cap at 30 days
            *secs = (*secs).min(30 * 24 * 3600);
        }
        if let Some(ref mut max_ctx) = req.max_context_tokens {
            if *max_ctx <= 0 {
                return Err(OrthicError::invalid_param(
                    "max_context_tokens must be positive",
                ));
            }
            *max_ctx = (*max_ctx).min(2_000_000);
        }
        if let Some(ref mut max) = req.max_turns {
            if *max <= 0 {
                return Err(OrthicError::invalid_param("max_turns must be positive"));
            }
            *max = (*max).min(10_000);
        }
        let expires_at = req
            .expires_in_seconds
            .map(|secs| chrono::Utc::now() + chrono::Duration::seconds(secs));

        let mut cs = LmSessionChangeset::new()
            .id(&id)
            .workspace_id(&ak.workspace_id)
            .organization_id(&ak.organization_id)
            .api_key_id(Some(ak.id.clone()))
            .status("active")
            .model(req.model)
            .system_prompt(req.system_prompt)
            .metadata(req.metadata)
            .expires_at(expires_at)
            .managed_context(req.managed_context.unwrap_or(false));
        if let Some(mt) = req.max_turns {
            cs = cs.max_turns(Some(mt));
        }
        if let Some(mct) = req.max_context_tokens {
            cs = cs.max_context_tokens(Some(mct));
        }

        debug_!(session_id = %id, workspace = %ak.workspace_id, "creating session");

        let session = self
            .session_store
            .create(cs)
            .await
            .map_err(|e| OrthicError::internal(format!("session create failed: {e}")))?;

        Ok(session_to_json(&session))
    }

    async fn session_get(
        &self,
        api_key: &str,
        session_id: &str,
    ) -> Result<serde_json::Value, OrthicError> {
        let ak = self.resolve_api_key(api_key).await?;

        let session = self
            .session_store
            .get(session_id)
            .await
            .map_err(|_| OrthicError::not_found(format!("session: {session_id}")))?;

        // Verify workspace ownership
        if session.workspace_id != ak.workspace_id {
            return Err(OrthicError::not_found(format!("session: {session_id}")));
        }

        Ok(session_to_json(&session))
    }

    async fn session_delete(
        &self,
        api_key: &str,
        session_id: &str,
    ) -> Result<serde_json::Value, OrthicError> {
        let ak = self.resolve_api_key(api_key).await?;

        // Verify workspace ownership before delete
        let session = self
            .session_store
            .get(session_id)
            .await
            .map_err(|_| OrthicError::not_found(format!("session: {session_id}")))?;

        if session.workspace_id != ak.workspace_id {
            return Err(OrthicError::not_found(format!("session: {session_id}")));
        }

        self.session_store
            .delete(session_id)
            .await
            .map_err(|e| match &e {
                orthic_storage::StorageError::NotFound(_) => {
                    OrthicError::not_found(format!("session: {session_id}"))
                }
                _ => OrthicError::internal(format!("session delete failed: {e}")),
            })?;

        Ok(serde_json::json!({ "id": session_id, "deleted": true }))
    }
}

// ============================================================================
// Builder Pattern (ARCH-H002 fix)
// ============================================================================

/// Builder for `EnterpriseHooks`.
///
/// ARCH (ARCH-H002 fix): Provides a cleaner API than the 7-parameter constructor.
///
/// # Example
///
/// ```ignore
/// let hooks = EnterpriseHooksBuilder::new()
///     .gateway_cache(cache)
///     .quota(quota)
///     .billing(billing)
///     .encryption(encryption)
///     .http_config(&http_config)
///     .db_pool(pool)
///     .sidecar(sidecar) // optional
///     .build()?;
/// ```
#[derive(Default)]
pub struct EnterpriseHooksBuilder {
    gateway_cache: Option<Arc<GatewayCache>>,
    quota: Option<QuotaChecker>,
    billing: Option<BillingStore>,
    encryption: Option<Arc<EncryptionService>>,
    http_config: Option<HttpClientConfig>,
    db_pool: Option<orthic_storage::DbPool>,
    sidecar: Option<OptionalSidecar>,
}

impl EnterpriseHooksBuilder {
    /// Create a new builder.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the gateway cache.
    pub fn gateway_cache(mut self, cache: Arc<GatewayCache>) -> Self {
        self.gateway_cache = Some(cache);
        self
    }

    /// Set the quota checker.
    pub fn quota(mut self, quota: QuotaChecker) -> Self {
        self.quota = Some(quota);
        self
    }

    /// Set the billing store.
    pub fn billing(mut self, billing: BillingStore) -> Self {
        self.billing = Some(billing);
        self
    }

    /// Set the encryption service.
    pub fn encryption(mut self, encryption: Arc<EncryptionService>) -> Self {
        self.encryption = Some(encryption);
        self
    }

    /// Set the HTTP client configuration.
    pub fn http_config(mut self, config: &HttpClientConfig) -> Self {
        self.http_config = Some(config.clone());
        self
    }

    /// Set the database pool.
    pub fn db_pool(mut self, pool: orthic_storage::DbPool) -> Self {
        self.db_pool = Some(pool);
        self
    }

    /// Set the optional sidecar (defaults to disabled).
    pub fn sidecar(mut self, sidecar: OptionalSidecar) -> Self {
        self.sidecar = Some(sidecar);
        self
    }

    /// Build the `EnterpriseHooks` instance.
    ///
    /// # Errors
    ///
    /// Returns an error if any required field is missing.
    pub fn build(self) -> Result<EnterpriseHooks, OrthicError> {
        let gateway_cache = self
            .gateway_cache
            .ok_or_else(|| OrthicError::internal("gateway_cache is required"))?;
        let quota = self
            .quota
            .ok_or_else(|| OrthicError::internal("quota is required"))?;
        let billing = self
            .billing
            .ok_or_else(|| OrthicError::internal("billing is required"))?;
        let encryption = self
            .encryption
            .ok_or_else(|| OrthicError::internal("encryption is required"))?;
        let http_config = self
            .http_config
            .ok_or_else(|| OrthicError::internal("http_config is required"))?;
        let db_pool = self
            .db_pool
            .ok_or_else(|| OrthicError::internal("db_pool is required"))?;
        let sidecar = self.sidecar.unwrap_or_else(OptionalSidecar::disabled);

        Ok(EnterpriseHooks::with_sidecar(
            gateway_cache,
            quota,
            billing,
            encryption,
            &http_config,
            db_pool,
            sidecar,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ext_keys() {
        assert_eq!(ext_keys::API_KEY, "api_key");
        assert_eq!(ext_keys::ROUTE_ID, "route_id");
    }

    #[test]
    fn test_builder_missing_fields() {
        let result = EnterpriseHooksBuilder::new().build();
        assert!(result.is_err());
    }

    #[test]
    fn test_session_to_json_basic_fields() {
        let session = orthic_storage::LmSession {
            id: "sess_abc123".to_string(),
            workspace_id: "ws_1".to_string(),
            organization_id: "org_1".to_string(),
            api_key_id: Some("key_1".to_string()),
            model: Some("gpt-4o".to_string()),
            status: "active".to_string(),
            max_turns: Some(50),
            current_turn: 3,
            last_response_id: Some("resp_xyz".to_string()),
            system_prompt: Some("You are helpful.".to_string()),
            metadata: Some(serde_json::json!({"env": "prod"})),
            expires_at: None,
            managed_context: true,
            max_context_tokens: Some(4096),
            total_input_tokens: 100,
            total_output_tokens: 200,
            total_cost_microcents: 500,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        };

        let json = session_to_json(&session);
        assert_eq!(json["id"], "sess_abc123");
        assert_eq!(json["workspace_id"], "ws_1");
        assert_eq!(json["model"], "gpt-4o");
        assert_eq!(json["status"], "active");
        assert_eq!(json["current_turn"], 3);
        assert_eq!(json["max_turns"], 50);
        assert_eq!(json["last_response_id"], "resp_xyz");
        assert_eq!(json["system_prompt"], "You are helpful.");
        assert_eq!(json["metadata"]["env"], "prod");
        assert!(json["expires_at"].is_null());
        assert_eq!(json["managed_context"], true);
        assert_eq!(json["max_context_tokens"], 4096);
        assert_eq!(json["total_input_tokens"], 100);
        assert_eq!(json["total_output_tokens"], 200);
        assert_eq!(json["total_cost_microcents"], 500);
    }

    #[test]
    fn test_session_to_json_null_optional_fields() {
        let session = orthic_storage::LmSession {
            id: "sess_minimal".to_string(),
            workspace_id: "ws_1".to_string(),
            organization_id: "org_1".to_string(),
            api_key_id: None,
            model: None,
            status: "active".to_string(),
            max_turns: None,
            current_turn: 0,
            last_response_id: None,
            system_prompt: None,
            metadata: None,
            expires_at: None,
            managed_context: false,
            max_context_tokens: None,
            total_input_tokens: 0,
            total_output_tokens: 0,
            total_cost_microcents: 0,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        };

        let json = session_to_json(&session);
        assert_eq!(json["id"], "sess_minimal");
        assert!(json["model"].is_null());
        assert!(json["max_turns"].is_null());
        assert!(json["system_prompt"].is_null());
        assert!(json["metadata"].is_null());
        assert_eq!(json["current_turn"], 0);
        assert_eq!(json["managed_context"], false);
        assert!(json["max_context_tokens"].is_null());
    }
}
