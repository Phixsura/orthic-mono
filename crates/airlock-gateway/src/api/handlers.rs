//! Management API handlers.

use super::types::*;
use bytes::Bytes;
use chrono::{Duration, Utc};
use http::{Method, Request, Response, StatusCode};
use http_body_util::{BodyExt, Full};
use orthic_settings::{
    CachedSettingsStore, ListOptions as SettingsListOptions, PgSettingsStore, Scope,
    SetOptions as SettingsSetOptions, SettingDefinition, SettingValue, SettingsStore,
};
use orthic_storage::{
    encryption::EncryptionService, ApiKey, ApiKeyChangeset, BillingStore, ChatLog, ChatLogQuery,
    ChatLogStats, ChatLogStore, Endpoint, EndpointChangeset, PiiRule, PiiRuleChangeset,
    PiiRuleStore, Provider, ProviderChangeset, StatsGroupBy, Store,
};
use orthic_telemetry::{debug_, info_, warn_};
use std::collections::HashMap;
use std::sync::Arc;

type BoxBody = http_body_util::combinators::BoxBody<Bytes, std::convert::Infallible>;

/// Redis channel for PII rules hot-reload notifications.
const PII_RELOAD_CHANNEL: &str = "pii:reload";

/// Management API handler.
#[derive(Clone)]
pub struct ManagementApi {
    store: Store,
    billing: BillingStore,
    chat_logs: ChatLogStore,
    pii_rules: PiiRuleStore,
    /// Optional settings store for configuration management.
    settings: Option<Arc<CachedSettingsStore<PgSettingsStore>>>,
    /// Optional encryption service for Provider API keys.
    encryption: Option<Arc<EncryptionService>>,
    /// Optional Redis client for hot-reload notifications.
    redis: Option<redis::Client>,
}

impl ManagementApi {
    pub fn new(
        store: Store,
        billing: BillingStore,
        chat_logs: ChatLogStore,
        pii_rules: PiiRuleStore,
    ) -> Self {
        Self {
            store,
            billing,
            chat_logs,
            pii_rules,
            settings: None,
            encryption: None,
            redis: None,
        }
    }

    /// Create with encryption service enabled.
    pub fn with_encryption(
        store: Store,
        billing: BillingStore,
        chat_logs: ChatLogStore,
        pii_rules: PiiRuleStore,
        encryption: Arc<EncryptionService>,
    ) -> Self {
        Self {
            store,
            billing,
            chat_logs,
            pii_rules,
            settings: None,
            encryption: Some(encryption),
            redis: None,
        }
    }

    /// Create with Redis for hot-reload notifications.
    pub fn with_redis(
        store: Store,
        billing: BillingStore,
        chat_logs: ChatLogStore,
        pii_rules: PiiRuleStore,
        redis_url: &str,
    ) -> Self {
        let redis = match redis::Client::open(redis_url) {
            Ok(client) => {
                info_!(redis_url = %redis_url, "Redis client initialized for PII hot-reload");
                Some(client)
            }
            Err(e) => {
                warn_!(error = %e, redis_url = %redis_url, "Failed to connect to Redis, PII hot-reload disabled");
                None
            }
        };
        Self {
            store,
            billing,
            chat_logs,
            pii_rules,
            settings: None,
            encryption: None,
            redis,
        }
    }

    /// Create with both encryption and Redis.
    pub fn with_encryption_and_redis(
        store: Store,
        billing: BillingStore,
        chat_logs: ChatLogStore,
        pii_rules: PiiRuleStore,
        encryption: Arc<EncryptionService>,
        redis_url: &str,
    ) -> Self {
        let redis = match redis::Client::open(redis_url) {
            Ok(client) => {
                info_!(redis_url = %redis_url, "Redis client initialized for PII hot-reload");
                Some(client)
            }
            Err(e) => {
                warn_!(error = %e, redis_url = %redis_url, "Failed to connect to Redis, PII hot-reload disabled");
                None
            }
        };
        Self {
            store,
            billing,
            chat_logs,
            pii_rules,
            settings: None,
            encryption: Some(encryption),
            redis,
        }
    }

    /// Add settings store support.
    pub fn with_settings(mut self, settings: Arc<CachedSettingsStore<PgSettingsStore>>) -> Self {
        self.settings = Some(settings);
        self
    }

    /// Route a management API request.
    /// Returns None if path doesn't match /api/v1/*.
    pub async fn route(
        &self,
        req: Request<hyper::body::Incoming>,
        owner_id: &str,
    ) -> Option<Response<BoxBody>> {
        let path = req.uri().path().to_string();
        let method = req.method().clone();
        let query = req.uri().query().map(|s| s.to_string());

        // Only handle /api/v1/* routes
        if !path.starts_with("/api/v1/") {
            return None;
        }

        // Parse path segments
        let segments: Vec<&str> = path
            .strip_prefix("/api/v1/")
            .unwrap()
            .split('/')
            .filter(|s| !s.is_empty())
            .collect();

        debug_!(method = %method, path = %path, segments = ?segments, "management api request");

        let result = match (method, segments.as_slice()) {
            // Providers
            (Method::GET, ["providers"]) => self.list_providers(owner_id).await,
            (Method::POST, ["providers"]) => self.create_provider(req, owner_id).await,
            (Method::GET, ["providers", id]) => self.get_provider(id, owner_id).await,
            (Method::PUT, ["providers", id]) => {
                let id = id.to_string();
                self.update_provider(req, &id, owner_id).await
            }
            (Method::DELETE, ["providers", id]) => self.delete_provider(id, owner_id).await,

            // Endpoints
            (Method::GET, ["endpoints"]) => self.list_endpoints(owner_id).await,
            (Method::POST, ["endpoints"]) => self.create_endpoint(req, owner_id).await,
            (Method::GET, ["endpoints", id]) => self.get_endpoint(id, owner_id).await,
            (Method::PUT, ["endpoints", id]) => {
                let id = id.to_string();
                self.update_endpoint(req, &id, owner_id).await
            }
            (Method::DELETE, ["endpoints", id]) => self.delete_endpoint(id, owner_id).await,

            // API Keys
            (Method::GET, ["keys"]) => self.list_api_keys(owner_id).await,
            (Method::POST, ["keys"]) => self.create_api_key(req, owner_id).await,
            (Method::GET, ["keys", id]) => self.get_api_key(id, owner_id).await,
            (Method::PUT, ["keys", id]) => {
                let id = id.to_string();
                self.update_api_key(req, &id, owner_id).await
            }
            (Method::DELETE, ["keys", id]) => self.delete_api_key(id, owner_id).await,

            // Usage & Credits
            (Method::GET, ["usage"]) => self.get_usage(query.as_deref(), owner_id).await,
            (Method::GET, ["credits"]) => self.get_credits(owner_id).await,

            // Chat Logs
            (Method::GET, ["chat-logs"]) => self.list_chat_logs(query.as_deref(), owner_id).await,
            (Method::GET, ["chat-logs", "stats"]) => {
                self.get_chat_logs_stats(query.as_deref(), owner_id).await
            }
            (Method::GET, ["chat-logs", request_id]) => {
                self.get_chat_log(request_id, owner_id).await
            }

            // PII Rules
            (Method::GET, ["pii-rules"]) => self.list_pii_rules(query.as_deref()).await,
            (Method::POST, ["pii-rules"]) => self.create_pii_rule(req).await,
            (Method::GET, ["pii-rules", id]) => self.get_pii_rule(id).await,
            (Method::PUT, ["pii-rules", id]) => match id.parse::<i32>() {
                Ok(id) => self.update_pii_rule(req, id).await,
                Err(_) => Err(bad_request("Invalid rule ID")),
            },
            (Method::DELETE, ["pii-rules", id]) => match id.parse::<i32>() {
                Ok(id) => self.delete_pii_rule(id).await,
                Err(_) => Err(bad_request("Invalid rule ID")),
            },
            (Method::POST, ["pii-rules", "reload"]) => self.reload_pii_rules().await,

            // Settings - Definitions
            (Method::GET, ["settings", "definitions"]) => {
                self.list_settings_definitions(query.as_deref()).await
            }
            (Method::GET, ["settings", "definitions", key]) => {
                self.get_settings_definition(key).await
            }

            // Settings - Values (scoped)
            // GET /settings/values?key=xxx&scope=global
            // GET /settings/values?key=xxx&scope=tenant&scope_id=acme
            (Method::GET, ["settings", "values"]) => {
                self.get_setting_value(query.as_deref(), owner_id).await
            }
            // PUT /settings/values?key=xxx&scope=global
            (Method::PUT, ["settings", "values"]) => {
                self.set_setting_value(req, query.as_deref(), owner_id)
                    .await
            }
            // DELETE /settings/values?key=xxx&scope=tenant&scope_id=acme
            (Method::DELETE, ["settings", "values"]) => {
                self.delete_setting_value(query.as_deref(), owner_id).await
            }

            // Settings - Get with inheritance info
            (Method::GET, ["settings", "values", "source"]) => {
                self.get_setting_with_source(query.as_deref(), owner_id)
                    .await
            }

            // Settings - Batch operations
            (Method::POST, ["settings", "batch"]) => self.batch_get_settings(req, owner_id).await,

            // Settings - Audit log
            (Method::GET, ["settings", "audit"]) => {
                self.list_settings_audit_log(query.as_deref()).await
            }

            _ => Err((StatusCode::NOT_FOUND, ApiError::not_found("route"))),
        };

        Some(match result {
            Ok(resp) => resp,
            Err((status, error)) => json_response(status, &error),
        })
    }

    // ========================================================
    // Provider handlers
    // ========================================================

    async fn list_providers(&self, owner_id: &str) -> ApiResult {
        let providers = self
            .store
            .list_providers(Some(owner_id))
            .await
            .map_err(storage_error)?;

        let response = ListProvidersResponse {
            providers: providers.into_iter().map(Into::into).collect(),
        };

        Ok(json_response(StatusCode::OK, &response))
    }

    async fn create_provider(
        &self,
        req: Request<hyper::body::Incoming>,
        owner_id: &str,
    ) -> ApiResult {
        let body = read_body(req).await?;
        let input: CreateProviderRequest =
            serde_json::from_slice(&body).map_err(|e| bad_request(&e.to_string()))?;

        // Determine base_url based on provider_type
        let base_url = input
            .base_url
            .unwrap_or_else(|| default_base_url(&input.provider_type).to_string());

        // Build provider changeset
        let mut new_provider = ProviderChangeset::new()
            .name(input.name)
            .provider_type(input.provider_type)
            .mode(input.mode)
            .base_url(base_url)
            .source("byok")
            .owner_id(Some(owner_id.to_string()))
            .owner_type("user");

        // Encrypt API key if encryption is enabled
        if let Some(ref encryption) = self.encryption {
            // For BYOK, org_id is None (user-level), use platform DEK
            match encryption.encrypt_api_key(None, &input.api_key).await {
                Ok(encrypted) => {
                    info_!(owner_id = %owner_id, "encrypted provider API key");
                    // Store ciphertext as hex-encoded string, nonce as base64
                    new_provider = new_provider
                        .api_key_encrypted(Some(hex::encode(&encrypted.ciphertext)))
                        .api_key_nonce(Some(base64::Engine::encode(
                            &base64::engine::general_purpose::STANDARD,
                            encrypted.nonce,
                        )));
                }
                Err(e) => {
                    warn_!(error = %e, "failed to encrypt API key, storing plaintext");
                    new_provider = new_provider.api_key(Some(input.api_key));
                }
            }
        } else {
            // No encryption, store plaintext
            new_provider = new_provider.api_key(Some(input.api_key));
        }

        let provider = self
            .store
            .create_provider(new_provider)
            .await
            .map_err(storage_error)?;

        Ok(json_response(
            StatusCode::CREATED,
            &ProviderResponse::from(provider),
        ))
    }

    async fn get_provider(&self, id: &str, owner_id: &str) -> ApiResult {
        let provider = self.store.get_provider(id).await.map_err(storage_error)?;

        // Verify ownership for BYOK providers
        if provider.source == "byok" && provider.owner_id.as_deref() != Some(owner_id) {
            return Err((
                StatusCode::FORBIDDEN,
                ApiError::forbidden("Cannot access another user's provider"),
            ));
        }

        Ok(json_response(
            StatusCode::OK,
            &ProviderResponse::from(provider),
        ))
    }

    async fn update_provider(
        &self,
        req: Request<hyper::body::Incoming>,
        id: &str,
        owner_id: &str,
    ) -> ApiResult {
        // Verify ownership for BYOK providers
        let existing = self.store.get_provider(id).await.map_err(storage_error)?;
        if existing.source == "byok" {
            if existing.owner_id.as_deref() != Some(owner_id) {
                return Err((
                    StatusCode::FORBIDDEN,
                    ApiError::forbidden("Cannot modify another user's provider"),
                ));
            }
        } else {
            return Err((
                StatusCode::FORBIDDEN,
                ApiError::forbidden("Cannot modify platform provider"),
            ));
        }

        let body = read_body(req).await?;
        let input: UpdateProviderRequest =
            serde_json::from_slice(&body).map_err(|e| bad_request(&e.to_string()))?;

        // Handle API key update with encryption
        let provider = if let Some(ref api_key) = input.api_key {
            if let Some(ref encryption) = self.encryption {
                // Encrypt the new API key
                match encryption.encrypt_api_key(None, api_key).await {
                    Ok(encrypted) => {
                        info_!(provider_id = %id, "encrypted updated provider API key");
                        self.store
                            .update_provider_encrypted(
                                id,
                                input.name.as_deref(),
                                Some(&encrypted.ciphertext),
                                Some(&encrypted.nonce),
                                input.enabled,
                            )
                            .await
                            .map_err(storage_error)?
                    }
                    Err(e) => {
                        warn_!(error = %e, "failed to encrypt API key update, storing plaintext");
                        self.store
                            .update_provider(
                                id,
                                input.name.as_deref(),
                                Some(api_key),
                                input.enabled,
                            )
                            .await
                            .map_err(storage_error)?
                    }
                }
            } else {
                // No encryption, update plaintext
                self.store
                    .update_provider(id, input.name.as_deref(), Some(api_key), input.enabled)
                    .await
                    .map_err(storage_error)?
            }
        } else {
            // No API key change
            self.store
                .update_provider(id, input.name.as_deref(), None, input.enabled)
                .await
                .map_err(storage_error)?
        };

        Ok(json_response(
            StatusCode::OK,
            &ProviderResponse::from(provider),
        ))
    }

    async fn delete_provider(&self, id: &str, owner_id: &str) -> ApiResult {
        // Verify ownership
        let existing = self.store.get_provider(id).await.map_err(storage_error)?;
        if existing.source == "byok" {
            if existing.owner_id.as_deref() != Some(owner_id) {
                return Err((
                    StatusCode::FORBIDDEN,
                    ApiError::forbidden("Cannot delete another user's provider"),
                ));
            }
        } else {
            return Err((
                StatusCode::FORBIDDEN,
                ApiError::forbidden("Cannot delete platform provider"),
            ));
        }

        self.store
            .delete_provider(id)
            .await
            .map_err(storage_error)?;

        Ok(no_content_response())
    }

    // ========================================================
    // Endpoint handlers
    // ========================================================

    async fn list_endpoints(&self, owner_id: &str) -> ApiResult {
        let endpoints = self
            .store
            .list_endpoints(owner_id)
            .await
            .map_err(storage_error)?;

        let response = ListEndpointsResponse {
            endpoints: endpoints.into_iter().map(Into::into).collect(),
        };

        Ok(json_response(StatusCode::OK, &response))
    }

    async fn create_endpoint(
        &self,
        req: Request<hyper::body::Incoming>,
        owner_id: &str,
    ) -> ApiResult {
        let body = read_body(req).await?;
        let input: CreateEndpointRequest =
            serde_json::from_slice(&body).map_err(|e| bad_request(&e.to_string()))?;

        // Validate rate limits
        validate_rate_limits(
            input.rpm_limit,
            input.tpm_limit,
            input.rpd_limit,
            input.tpd_limit,
        )?;

        // Verify provider exists
        self.store
            .get_provider(&input.provider_id)
            .await
            .map_err(|_| {
                (
                    StatusCode::BAD_REQUEST,
                    ApiError::bad_request("Provider not found"),
                )
            })?;

        let new_endpoint = EndpointChangeset::new()
            .name(input.name)
            .model(input.model)
            .provider_id(input.provider_id)
            .owner_id(owner_id)
            .owner_type("user")
            .rpm_limit(input.rpm_limit)
            .tpm_limit(input.tpm_limit)
            .rpd_limit(input.rpd_limit)
            .tpd_limit(input.tpd_limit)
            .tpm_limit_monthly(input.tpm_limit_monthly)
            .fallback_endpoint_id(input.fallback_endpoint_id);

        let endpoint = self
            .store
            .create_endpoint(new_endpoint)
            .await
            .map_err(storage_error)?;

        Ok(json_response(
            StatusCode::CREATED,
            &EndpointResponse::from(endpoint),
        ))
    }

    async fn get_endpoint(&self, id: &str, owner_id: &str) -> ApiResult {
        let endpoint = self.store.get_endpoint(id).await.map_err(storage_error)?;

        // Verify ownership
        if endpoint.owner_id != owner_id {
            return Err((
                StatusCode::FORBIDDEN,
                ApiError::forbidden("Cannot access another user's endpoint"),
            ));
        }

        Ok(json_response(
            StatusCode::OK,
            &EndpointResponse::from(endpoint),
        ))
    }

    async fn update_endpoint(
        &self,
        req: Request<hyper::body::Incoming>,
        id: &str,
        owner_id: &str,
    ) -> ApiResult {
        // Verify ownership
        let existing = self.store.get_endpoint(id).await.map_err(storage_error)?;
        if existing.owner_id != owner_id {
            return Err((
                StatusCode::FORBIDDEN,
                ApiError::forbidden("Cannot modify another user's endpoint"),
            ));
        }

        let body = read_body(req).await?;
        let input: UpdateEndpointRequest =
            serde_json::from_slice(&body).map_err(|e| bad_request(&e.to_string()))?;

        let endpoint = self
            .store
            .update_endpoint(id, input.rpm_limit, input.tpm_limit, input.enabled)
            .await
            .map_err(storage_error)?;

        Ok(json_response(
            StatusCode::OK,
            &EndpointResponse::from(endpoint),
        ))
    }

    async fn delete_endpoint(&self, id: &str, owner_id: &str) -> ApiResult {
        // Verify ownership
        let existing = self.store.get_endpoint(id).await.map_err(storage_error)?;
        if existing.owner_id != owner_id {
            return Err((
                StatusCode::FORBIDDEN,
                ApiError::forbidden("Cannot delete another user's endpoint"),
            ));
        }

        self.store
            .delete_endpoint(id)
            .await
            .map_err(storage_error)?;

        Ok(no_content_response())
    }

    // ========================================================
    // API Key handlers
    // ========================================================

    async fn list_api_keys(&self, owner_id: &str) -> ApiResult {
        let keys = self
            .store
            .list_api_keys(owner_id)
            .await
            .map_err(storage_error)?;

        let response = ListApiKeysResponse {
            keys: keys.into_iter().map(Into::into).collect(),
        };

        Ok(json_response(StatusCode::OK, &response))
    }

    async fn create_api_key(
        &self,
        req: Request<hyper::body::Incoming>,
        owner_id: &str,
    ) -> ApiResult {
        let body = read_body(req).await?;
        let input: CreateApiKeyRequest =
            serde_json::from_slice(&body).map_err(|e| bad_request(&e.to_string()))?;

        // Validate rate limits
        validate_rate_limits(
            input.rpm_limit,
            input.tpm_limit,
            input.rpd_limit,
            input.tpd_limit,
        )?;

        let new_key = ApiKeyChangeset::new()
            .name(input.name.clone())
            .owner_id(owner_id)
            .owner_type(&input.owner_type)
            .allowed_endpoint_ids(input.allowed_endpoint_ids.clone())
            .rpm_limit(input.rpm_limit)
            .tpm_limit(input.tpm_limit)
            .rpd_limit(input.rpd_limit)
            .tpd_limit(input.tpd_limit)
            .expires_at(input.expires_at);

        let key_with_secret = self
            .store
            .create_api_key(new_key)
            .await
            .map_err(storage_error)?;

        // Return the secret only once
        let response = CreateApiKeyResponse {
            id: key_with_secret.key.id.clone(),
            key: key_with_secret.secret,
            key_prefix: key_with_secret.key.key_prefix.clone(),
            name: input.name,
            owner_id: owner_id.to_string(),
            allowed_endpoint_ids: input.allowed_endpoint_ids,
            created_at: key_with_secret.key.created_at,
        };

        Ok(json_response(StatusCode::CREATED, &response))
    }

    async fn get_api_key(&self, id: &str, owner_id: &str) -> ApiResult {
        let keys = self
            .store
            .list_api_keys(owner_id)
            .await
            .map_err(storage_error)?;
        let key = keys
            .into_iter()
            .find(|k| k.id == id)
            .ok_or_else(|| (StatusCode::NOT_FOUND, ApiError::not_found("API key")))?;

        Ok(json_response(StatusCode::OK, &ApiKeyResponse::from(key)))
    }

    async fn update_api_key(
        &self,
        req: Request<hyper::body::Incoming>,
        id: &str,
        owner_id: &str,
    ) -> ApiResult {
        // Verify ownership by listing user's keys
        let keys = self
            .store
            .list_api_keys(owner_id)
            .await
            .map_err(storage_error)?;
        if !keys.iter().any(|k| k.id == id) {
            return Err((StatusCode::NOT_FOUND, ApiError::not_found("API key")));
        }

        let body = read_body(req).await?;
        let input: UpdateApiKeyRequest =
            serde_json::from_slice(&body).map_err(|e| bad_request(&e.to_string()))?;

        let key = self
            .store
            .update_api_key(
                id,
                input.name.as_deref(),
                input.allowed_endpoint_ids,
                input.rpm_limit,
                input.tpm_limit,
                input.enabled,
            )
            .await
            .map_err(storage_error)?;

        Ok(json_response(StatusCode::OK, &ApiKeyResponse::from(key)))
    }

    async fn delete_api_key(&self, id: &str, owner_id: &str) -> ApiResult {
        // Verify ownership
        let keys = self
            .store
            .list_api_keys(owner_id)
            .await
            .map_err(storage_error)?;
        if !keys.iter().any(|k| k.id == id) {
            return Err((StatusCode::NOT_FOUND, ApiError::not_found("API key")));
        }

        self.store.delete_api_key(id).await.map_err(storage_error)?;

        Ok(no_content_response())
    }

    // ========================================================
    // Usage & Credits handlers
    // ========================================================

    async fn get_usage(&self, query: Option<&str>, owner_id: &str) -> ApiResult {
        // Parse query params
        let query = query.unwrap_or("");
        let params = parse_query(query);

        let end = params
            .get("end")
            .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
            .map(|d| d.with_timezone(&Utc))
            .unwrap_or_else(Utc::now);

        let start = params
            .get("start")
            .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
            .map(|d| d.with_timezone(&Utc))
            .unwrap_or_else(|| end - Duration::days(30));

        let group_by = params.get("group_by").map(|s| s.as_str());

        // Get summary
        let summary = self
            .billing
            .get_usage_summary(owner_id, start, end)
            .await
            .map_err(storage_error)?;

        // Get by endpoint if requested
        let by_endpoint = if group_by == Some("endpoint") {
            let usage = self
                .billing
                .get_usage_by_endpoint(owner_id, start, end)
                .await
                .map_err(storage_error)?;
            Some(
                usage
                    .into_iter()
                    .map(|u| EndpointUsageResponse {
                        endpoint_id: u.endpoint_id,
                        model: u.model,
                        request_count: u.request_count,
                        input_tokens: u.input_tokens,
                        output_tokens: u.output_tokens,
                        total_cost: u.total_cost,
                    })
                    .collect(),
            )
        } else {
            None
        };

        let response = UsageResponse {
            summary: UsageSummaryResponse {
                total_requests: summary.request_count,
                total_input_tokens: summary.total_input_tokens,
                total_output_tokens: summary.total_output_tokens,
                total_cost: summary.total_cost,
                total_service_fee: summary.total_service_fee,
            },
            by_endpoint,
        };

        Ok(json_response(StatusCode::OK, &response))
    }

    async fn get_credits(&self, owner_id: &str) -> ApiResult {
        let account = self
            .billing
            .get_or_create_account(owner_id)
            .await
            .map_err(storage_error)?;

        let response = CreditsResponse {
            balance: account.balance,
            currency: account.currency,
            credit_limit: account.credit_limit,
        };

        Ok(json_response(StatusCode::OK, &response))
    }

    // ========================================================
    // Chat Logs handlers
    // ========================================================

    async fn list_chat_logs(&self, query: Option<&str>, owner_id: &str) -> ApiResult {
        let params = parse_query(query.unwrap_or(""));

        // Build query
        let log_query = ChatLogQuery {
            api_key_id: params.get("api_key_id").cloned(),
            organization_id: params.get("organization_id").cloned(),
            model: params.get("model").cloned(),
            provider: params.get("provider").cloned(),
            status: params.get("status").cloned(),
            risk_level: params.get("risk_level").cloned(),
            start_time: params
                .get("start_time")
                .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
                .map(|d| d.with_timezone(&Utc)),
            end_time: params
                .get("end_time")
                .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
                .map(|d| d.with_timezone(&Utc)),
            min_tokens: params.get("min_tokens").and_then(|s| s.parse().ok()),
            max_tokens: params.get("max_tokens").and_then(|s| s.parse().ok()),
            limit: params.get("limit").and_then(|s| s.parse().ok()),
            offset: params.get("offset").and_then(|s| s.parse().ok()),
            order: params.get("order").cloned(),
        };

        // Authorization: Get user's API keys and filter logs to only those keys
        let user_api_keys = self
            .store
            .list_api_keys(owner_id)
            .await
            .map_err(storage_error)?;
        let user_api_key_ids: Vec<String> = user_api_keys.iter().map(|k| k.id.clone()).collect();

        // If user has no API keys, return empty result
        if user_api_key_ids.is_empty() {
            return Ok(json_response(
                StatusCode::OK,
                &ListChatLogsResponse {
                    data: vec![],
                    pagination: PaginationResponse {
                        total: 0,
                        limit: log_query.limit.unwrap_or(100),
                        offset: log_query.offset.unwrap_or(0),
                        has_more: false,
                    },
                },
            ));
        }

        // Get logs and filter by user's API keys
        let logs = self
            .chat_logs
            .list(log_query.clone())
            .await
            .map_err(storage_error)?;
        let filtered_logs: Vec<ChatLog> = logs
            .into_iter()
            .filter(|log| {
                log.api_key_id
                    .as_ref()
                    .is_some_and(|id| user_api_key_ids.contains(id))
            })
            .collect();

        // Count is also filtered (approximate - in production, add owner_id filter to SQL query)
        let total = filtered_logs.len() as i64;

        let limit = log_query.limit.unwrap_or(100);
        let offset = log_query.offset.unwrap_or(0);

        let response = ListChatLogsResponse {
            data: filtered_logs.into_iter().map(Into::into).collect(),
            pagination: PaginationResponse {
                total,
                limit,
                offset,
                has_more: offset + limit < total,
            },
        };

        Ok(json_response(StatusCode::OK, &response))
    }

    async fn get_chat_log(&self, request_id: &str, owner_id: &str) -> ApiResult {
        let log = self
            .chat_logs
            .get(request_id)
            .await
            .map_err(storage_error)?;

        // Authorization: Verify the log belongs to one of the user's API keys
        let user_api_keys = self
            .store
            .list_api_keys(owner_id)
            .await
            .map_err(storage_error)?;
        let user_api_key_ids: Vec<String> = user_api_keys.iter().map(|k| k.id.clone()).collect();

        let is_authorized = log
            .api_key_id
            .as_ref()
            .is_some_and(|id| user_api_key_ids.contains(id));

        if !is_authorized {
            return Err((
                StatusCode::FORBIDDEN,
                ApiError::forbidden("access denied to this chat log"),
            ));
        }

        Ok(json_response(StatusCode::OK, &ChatLogResponse::from(log)))
    }

    async fn get_chat_logs_stats(&self, query: Option<&str>, owner_id: &str) -> ApiResult {
        let params = parse_query(query.unwrap_or(""));

        let end = params
            .get("end_time")
            .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
            .map(|d| d.with_timezone(&Utc))
            .unwrap_or_else(Utc::now);

        let start = params
            .get("start_time")
            .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
            .map(|d| d.with_timezone(&Utc))
            .unwrap_or_else(|| end - Duration::days(7));

        let group_by = match params.get("group_by").map(|s| s.as_str()) {
            Some("model") => StatsGroupBy::Model,
            Some("provider") => StatsGroupBy::Provider,
            Some("status") => StatsGroupBy::Status,
            Some("hour") => StatsGroupBy::Hour,
            Some("day") => StatsGroupBy::Day,
            _ => StatsGroupBy::Model, // default
        };

        let org_id = params.get("organization_id").map(|s| s.as_str());

        // Authorization: Get user's API keys and filter stats to only those keys
        let user_api_keys = self
            .store
            .list_api_keys(owner_id)
            .await
            .map_err(storage_error)?;
        let user_api_key_ids: Vec<String> = user_api_keys.iter().map(|k| k.id.clone()).collect();

        // If user has no API keys, return empty stats
        if user_api_key_ids.is_empty() {
            return Ok(json_response(
                StatusCode::OK,
                &ChatLogsStatsResponse {
                    data: vec![],
                    period: PeriodResponse { start, end },
                },
            ));
        }

        let stats = self
            .chat_logs
            .stats(start, end, group_by, org_id, Some(&user_api_key_ids))
            .await
            .map_err(storage_error)?;

        let response = ChatLogsStatsResponse {
            data: stats.into_iter().map(Into::into).collect(),
            period: PeriodResponse { start, end },
        };

        Ok(json_response(StatusCode::OK, &response))
    }

    // ========================================================
    // PII Rules handlers
    // ========================================================

    async fn list_pii_rules(&self, query: Option<&str>) -> ApiResult {
        let params = parse_query(query.unwrap_or(""));
        let include_disabled = params
            .get("include_disabled")
            .map(|s| s == "true")
            .unwrap_or(false);
        let category = params.get("category");

        let rules = if let Some(cat) = category {
            self.pii_rules
                .list_by_category(cat)
                .await
                .map_err(storage_error)?
        } else if include_disabled {
            self.pii_rules.list_all().await.map_err(storage_error)?
        } else {
            self.pii_rules.list_enabled().await.map_err(storage_error)?
        };

        let response = ListPiiRulesResponse {
            rules: rules.into_iter().map(Into::into).collect(),
        };

        Ok(json_response(StatusCode::OK, &response))
    }

    async fn get_pii_rule(&self, id: &str) -> ApiResult {
        let id: i32 = id.parse().map_err(|_| bad_request("Invalid rule ID"))?;
        let rule = self.pii_rules.get(id).await.map_err(storage_error)?;
        Ok(json_response(StatusCode::OK, &PiiRuleResponse::from(rule)))
    }

    async fn create_pii_rule(&self, req: Request<hyper::body::Incoming>) -> ApiResult {
        let body = read_body(req).await?;
        let input: CreatePiiRuleRequest =
            serde_json::from_slice(&body).map_err(|e| bad_request(&e.to_string()))?;

        // Validate regex pattern
        if regex::Regex::new(&input.pattern).is_err() {
            return Err(bad_request("Invalid regex pattern"));
        }

        let changeset = PiiRuleChangeset::new()
            .name(&input.name)
            .display_name(&input.display_name)
            .pattern(&input.pattern)
            .category(&input.category)
            .description(input.description)
            .validator_name(input.validator_name)
            .confidence(format!("{:.2}", input.confidence.unwrap_or(0.95)))
            .mask_mode(input.mask_mode.as_deref().unwrap_or("partial"))
            .mask_pattern(input.mask_pattern)
            .risk_level(input.risk_level.as_deref().unwrap_or("medium"))
            .priority(input.priority.unwrap_or(100))
            .is_enabled(input.is_enabled.unwrap_or(true));

        let id = self
            .pii_rules
            .create(changeset)
            .await
            .map_err(storage_error)?;
        let rule = self.pii_rules.get(id).await.map_err(storage_error)?;

        info_!(rule_id = id, name = %input.name, "created PII rule");

        // Notify all instances to reload PII rules
        self.publish_pii_reload("created", Some(id), Some(&input.name))
            .await;

        Ok(json_response(
            StatusCode::CREATED,
            &PiiRuleResponse::from(rule),
        ))
    }

    async fn update_pii_rule(&self, req: Request<hyper::body::Incoming>, id: i32) -> ApiResult {
        let body = read_body(req).await?;
        let input: UpdatePiiRuleRequest =
            serde_json::from_slice(&body).map_err(|e| bad_request(&e.to_string()))?;

        // Validate regex pattern if provided
        if let Some(ref pattern) = input.pattern {
            if regex::Regex::new(pattern).is_err() {
                return Err(bad_request("Invalid regex pattern"));
            }
        }

        let mut changeset = PiiRuleChangeset::new();
        if let Some(name) = input.name {
            changeset = changeset.name(&name);
        }
        if let Some(display_name) = input.display_name {
            changeset = changeset.display_name(&display_name);
        }
        if let Some(pattern) = input.pattern {
            changeset = changeset.pattern(&pattern);
        }
        if let Some(category) = input.category {
            changeset = changeset.category(&category);
        }
        if let Some(description) = input.description {
            changeset = changeset.description(description);
        }
        if let Some(validator_name) = input.validator_name {
            changeset = changeset.validator_name(validator_name);
        }
        if let Some(confidence) = input.confidence {
            changeset = changeset.confidence(format!("{:.2}", confidence));
        }
        if let Some(mask_mode) = input.mask_mode {
            changeset = changeset.mask_mode(&mask_mode);
        }
        if let Some(mask_pattern) = input.mask_pattern {
            changeset = changeset.mask_pattern(mask_pattern);
        }
        if let Some(risk_level) = input.risk_level {
            changeset = changeset.risk_level(&risk_level);
        }
        if let Some(priority) = input.priority {
            changeset = changeset.priority(priority);
        }
        if let Some(is_enabled) = input.is_enabled {
            changeset = changeset.is_enabled(is_enabled);
        }

        self.pii_rules
            .update(id, changeset)
            .await
            .map_err(storage_error)?;
        let rule = self.pii_rules.get(id).await.map_err(storage_error)?;

        info_!(rule_id = id, "updated PII rule");

        // Notify all instances to reload PII rules
        self.publish_pii_reload("updated", Some(id), Some(&rule.name))
            .await;

        Ok(json_response(StatusCode::OK, &PiiRuleResponse::from(rule)))
    }

    async fn delete_pii_rule(&self, id: i32) -> ApiResult {
        self.pii_rules.delete(id).await.map_err(storage_error)?;
        info_!(rule_id = id, "deleted PII rule");

        // Notify all instances to reload PII rules
        self.publish_pii_reload("deleted", Some(id), None).await;

        Ok(no_content_response())
    }

    async fn reload_pii_rules(&self) -> ApiResult {
        info_!("PII rules reload requested");

        // Notify all instances to reload PII rules
        self.publish_pii_reload("reload", None, None).await;

        Ok(json_response(
            StatusCode::OK,
            &serde_json::json!({
                "status": "ok",
                "message": "Reload signal sent to all instances"
            }),
        ))
    }

    /// Publish PII reload notification to Redis.
    async fn publish_pii_reload(
        &self,
        action: &str,
        rule_id: Option<i32>,
        rule_name: Option<&str>,
    ) {
        let Some(redis) = &self.redis else {
            debug_!("Redis not configured, skipping PII reload notification");
            return;
        };

        let payload = serde_json::json!({
            "action": action,
            "rule_id": rule_id,
            "rule_name": rule_name,
            "timestamp": chrono::Utc::now().to_rfc3339(),
        });

        match redis.get_multiplexed_async_connection().await {
            Ok(mut conn) => {
                let result: Result<(), redis::RedisError> = redis::cmd("PUBLISH")
                    .arg(PII_RELOAD_CHANNEL)
                    .arg(payload.to_string())
                    .query_async(&mut conn)
                    .await;

                match result {
                    Ok(_) => info_!(action = action, "published PII reload notification"),
                    Err(e) => warn_!(error = %e, "failed to publish PII reload notification"),
                }
            }
            Err(e) => warn_!(error = %e, "failed to connect to Redis for PII reload"),
        }
    }

    // ========================================================
    // Settings handlers
    // ========================================================

    /// Check if settings store is configured.
    fn require_settings(
        &self,
    ) -> Result<&Arc<CachedSettingsStore<PgSettingsStore>>, (StatusCode, ApiError)> {
        self.settings.as_ref().ok_or_else(|| {
            (
                StatusCode::SERVICE_UNAVAILABLE,
                ApiError::internal("Settings store not configured"),
            )
        })
    }

    /// List all settings definitions.
    async fn list_settings_definitions(&self, query: Option<&str>) -> ApiResult {
        let settings = self.require_settings()?;

        let params = query.map(parse_query).unwrap_or_default();
        let category = params.get("category").map(|s| s.as_str());

        let options = SettingsListOptions {
            category: category.map(|s| s.to_string()),
            include_disabled: params.get("include_disabled").is_some_and(|v| v == "true"),
            limit: params.get("limit").and_then(|s| s.parse().ok()),
            offset: params.get("offset").and_then(|s| s.parse().ok()),
        };

        let definitions = settings
            .list_definitions(options)
            .await
            .map_err(settings_error)?;

        let response = ListSettingsDefinitionsResponse {
            definitions: definitions.into_iter().map(Into::into).collect(),
        };

        Ok(json_response(StatusCode::OK, &response))
    }

    /// Get a single settings definition.
    async fn get_settings_definition(&self, key: &str) -> ApiResult {
        let settings = self.require_settings()?;

        let definition = settings
            .get_definition(key)
            .await
            .map_err(settings_error)?
            .ok_or_else(|| {
                (
                    StatusCode::NOT_FOUND,
                    ApiError::not_found("setting definition"),
                )
            })?;

        Ok(json_response(
            StatusCode::OK,
            &SettingDefinitionResponse::from(definition),
        ))
    }

    /// Get a setting value with scope inheritance.
    async fn get_setting_value(&self, query: Option<&str>, owner_id: &str) -> ApiResult {
        let settings = self.require_settings()?;

        let params = query.map(parse_query).unwrap_or_default();
        let key = params
            .get("key")
            .ok_or_else(|| bad_request("key parameter required"))?;
        let scope = parse_scope(&params, owner_id)?;

        let value = settings
            .get_merged(key, &scope)
            .await
            .map_err(settings_error)?;

        let response = GetSettingResponse {
            key: key.to_string(),
            value: value.as_json(),
            scope: scope_to_response(&scope),
        };

        Ok(json_response(StatusCode::OK, &response))
    }

    /// Get a setting value with full inheritance chain info.
    async fn get_setting_with_source(&self, query: Option<&str>, owner_id: &str) -> ApiResult {
        let settings = self.require_settings()?;

        let params = query.map(parse_query).unwrap_or_default();
        let key = params
            .get("key")
            .ok_or_else(|| bad_request("key parameter required"))?;
        let scope = parse_scope(&params, owner_id)?;

        let result = settings
            .get_with_source(key, &scope)
            .await
            .map_err(settings_error)?;

        let response = GetSettingWithSourceResponse {
            key: result.key,
            value: result.value.as_json(),
            effective_scope: scope_to_response(&result.effective_scope),
            inheritance_chain: result
                .inheritance_chain
                .into_iter()
                .map(|e| InheritanceEntryResponse {
                    scope: scope_to_response(&e.scope),
                    value: e.value.map(|v| v.as_json()),
                    is_source: e.is_source,
                })
                .collect(),
        };

        Ok(json_response(StatusCode::OK, &response))
    }

    /// Set a setting value at a specific scope.
    async fn set_setting_value(
        &self,
        req: Request<hyper::body::Incoming>,
        query: Option<&str>,
        owner_id: &str,
    ) -> ApiResult {
        let settings = self.require_settings()?;

        let params = query.map(parse_query).unwrap_or_default();
        let key = params
            .get("key")
            .ok_or_else(|| bad_request("key parameter required"))?;
        let scope = parse_scope(&params, owner_id)?;

        let body = read_body(req).await?;
        let input: SetSettingRequest =
            serde_json::from_slice(&body).map_err(|e| bad_request(&e.to_string()))?;

        // Convert JSON value to SettingValue
        let value = json_to_setting_value(input.value);

        settings
            .set(
                key,
                &scope,
                value.clone(),
                SettingsSetOptions::with_actor(owner_id),
            )
            .await
            .map_err(settings_error)?;

        info_!(key = %key, scope = %scope, actor = %owner_id, "setting updated");

        let response = GetSettingResponse {
            key: key.to_string(),
            value: value.as_json(),
            scope: scope_to_response(&scope),
        };

        Ok(json_response(StatusCode::OK, &response))
    }

    /// Delete a setting value at a specific scope.
    async fn delete_setting_value(&self, query: Option<&str>, owner_id: &str) -> ApiResult {
        let settings = self.require_settings()?;

        let params = query.map(parse_query).unwrap_or_default();
        let key = params
            .get("key")
            .ok_or_else(|| bad_request("key parameter required"))?;
        let scope = parse_scope(&params, owner_id)?;

        let deleted = settings
            .delete(key, &scope, Some(owner_id))
            .await
            .map_err(settings_error)?;

        if deleted {
            info_!(key = %key, scope = %scope, actor = %owner_id, "setting deleted");
            Ok(no_content_response())
        } else {
            Err((StatusCode::NOT_FOUND, ApiError::not_found("setting value")))
        }
    }

    /// Batch get multiple settings.
    async fn batch_get_settings(
        &self,
        req: Request<hyper::body::Incoming>,
        owner_id: &str,
    ) -> ApiResult {
        let settings = self.require_settings()?;

        let body = read_body(req).await?;

        #[derive(serde::Deserialize)]
        struct BatchRequest {
            keys: Vec<String>,
            scope: Option<String>,
            scope_id: Option<String>,
        }

        let input: BatchRequest =
            serde_json::from_slice(&body).map_err(|e| bad_request(&e.to_string()))?;

        let scope = match (input.scope.as_deref(), input.scope_id) {
            (Some("tenant"), Some(id)) => Scope::Tenant(id),
            (Some("tenant"), None) => Scope::Tenant(owner_id.to_string()),
            _ => Scope::Global,
        };

        let keys: Vec<&str> = input.keys.iter().map(|s| s.as_str()).collect();
        let values = settings
            .get_batch(&keys, &scope)
            .await
            .map_err(settings_error)?;

        let response = BatchGetSettingsResponse {
            settings: values.into_iter().map(|(k, v)| (k, v.as_json())).collect(),
        };

        Ok(json_response(StatusCode::OK, &response))
    }

    /// List settings audit log.
    async fn list_settings_audit_log(&self, query: Option<&str>) -> ApiResult {
        let settings = self.require_settings()?;

        let params = query.map(parse_query).unwrap_or_default();
        let key = params.get("key").map(|s| s.as_str());
        let limit = params
            .get("limit")
            .and_then(|s| s.parse().ok())
            .unwrap_or(100);

        let entries = settings
            .get_audit_log(key, None, None, None, limit)
            .await
            .map_err(settings_error)?;

        let response = ListSettingsAuditLogResponse {
            entries: entries.into_iter().map(Into::into).collect(),
        };

        Ok(json_response(StatusCode::OK, &response))
    }
}

// ============================================================
// Helper types and functions
// ============================================================

type ApiResult = Result<Response<BoxBody>, (StatusCode, ApiError)>;

fn json_response<T: serde::Serialize>(status: StatusCode, data: &T) -> Response<BoxBody> {
    let body = serde_json::to_vec(data).unwrap_or_default();
    Response::builder()
        .status(status)
        .header("content-type", "application/json")
        .body(full(body))
        .unwrap_or_else(|_| {
            Response::builder()
                .status(StatusCode::INTERNAL_SERVER_ERROR)
                .body(full(Bytes::from_static(b"internal server error")))
                .expect("static response")
        })
}

fn full(data: impl Into<Bytes>) -> BoxBody {
    use http_body_util::BodyExt;
    Full::new(data.into()).map_err(|_| unreachable!()).boxed()
}

fn empty_body() -> BoxBody {
    full(Bytes::new())
}

fn no_content_response() -> Response<BoxBody> {
    Response::builder()
        .status(StatusCode::NO_CONTENT)
        .body(empty_body())
        .unwrap_or_else(|_| {
            Response::builder()
                .status(StatusCode::INTERNAL_SERVER_ERROR)
                .body(empty_body())
                .expect("static response")
        })
}

async fn read_body(req: Request<hyper::body::Incoming>) -> Result<Bytes, (StatusCode, ApiError)> {
    req.collect().await.map(|b| b.to_bytes()).map_err(|e| {
        warn_!(error = %e, "failed to read request body");
        (
            StatusCode::BAD_REQUEST,
            ApiError::bad_request("Invalid request body"),
        )
    })
}

fn storage_error(e: orthic_storage::StorageError) -> (StatusCode, ApiError) {
    match &e {
        orthic_storage::StorageError::NotFound(msg) => {
            (StatusCode::NOT_FOUND, ApiError::not_found(msg))
        }
        orthic_storage::StorageError::Invalid(msg) => {
            (StatusCode::BAD_REQUEST, ApiError::bad_request(msg))
        }
        _ => {
            warn_!(error = %e, "storage error");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                ApiError::internal(&e.to_string()),
            )
        }
    }
}

fn bad_request(msg: &str) -> (StatusCode, ApiError) {
    (StatusCode::BAD_REQUEST, ApiError::bad_request(msg))
}

fn settings_error(e: orthic_settings::SettingsError) -> (StatusCode, ApiError) {
    use orthic_settings::SettingsError;
    match &e {
        SettingsError::UnknownKey(key) => (
            StatusCode::NOT_FOUND,
            ApiError::not_found(&format!("setting '{}'", key)),
        ),
        SettingsError::ScopeNotAllowed { key, scope, .. } => (
            StatusCode::BAD_REQUEST,
            ApiError::bad_request(&format!(
                "scope '{}' not allowed for setting '{}'",
                scope, key
            )),
        ),
        SettingsError::TypeMismatch {
            key,
            expected,
            actual,
        } => (
            StatusCode::BAD_REQUEST,
            ApiError::bad_request(&format!(
                "type mismatch for '{}': expected {}, got {}",
                key, expected, actual
            )),
        ),
        SettingsError::ValidationFailed { key, reason } => (
            StatusCode::BAD_REQUEST,
            ApiError::bad_request(&format!("validation failed for '{}': {}", key, reason)),
        ),
        SettingsError::ReadOnly(key) => (
            StatusCode::FORBIDDEN,
            ApiError::forbidden(&format!("setting '{}' is read-only", key)),
        ),
        SettingsError::InvalidEnumValue {
            key,
            value,
            allowed,
        } => (
            StatusCode::BAD_REQUEST,
            ApiError::bad_request(&format!(
                "invalid value '{}' for '{}', allowed: {:?}",
                value, key, allowed
            )),
        ),
        _ => {
            warn_!(error = %e, "settings error");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                ApiError::internal(&e.to_string()),
            )
        }
    }
}

/// Parse scope from query parameters.
fn parse_scope(
    params: &HashMap<String, String>,
    owner_id: &str,
) -> Result<Scope, (StatusCode, ApiError)> {
    let scope_type = params.get("scope").map(|s| s.as_str()).unwrap_or("global");
    let scope_id = params.get("scope_id").map(|s| s.as_str());

    match (scope_type, scope_id) {
        ("global", _) => Ok(Scope::Global),
        ("tenant", Some(id)) => Ok(Scope::Tenant(id.to_string())),
        ("tenant", None) => Ok(Scope::Tenant(owner_id.to_string())),
        _ => Err(bad_request(&format!("invalid scope type: {}", scope_type))),
    }
}

/// Convert Scope to response format.
fn scope_to_response(scope: &Scope) -> SettingScopeResponse {
    match scope {
        Scope::Global => SettingScopeResponse {
            scope_type: "global".to_string(),
            id: None,
        },
        Scope::Tenant(id) => SettingScopeResponse {
            scope_type: "tenant".to_string(),
            id: Some(id.clone()),
        },
    }
}

/// Convert JSON value to SettingValue.
fn json_to_setting_value(value: serde_json::Value) -> SettingValue {
    match value {
        serde_json::Value::String(s) => SettingValue::String(s),
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                SettingValue::Int(i)
            } else if let Some(f) = n.as_f64() {
                SettingValue::Float(f)
            } else {
                SettingValue::Json(serde_json::Value::Number(n))
            }
        }
        serde_json::Value::Bool(b) => SettingValue::Bool(b),
        other => SettingValue::Json(other),
    }
}

/// Validate rate limit values.
/// Rejects negative values and unreasonable zero values where they don't make sense.
fn validate_rate_limits(
    rpm_limit: Option<i32>,
    tpm_limit: Option<i32>,
    rpd_limit: Option<i32>,
    tpd_limit: Option<i64>,
) -> Result<(), (StatusCode, ApiError)> {
    if let Some(rpm) = rpm_limit {
        if rpm < 0 {
            return Err(bad_request("rpm_limit must be non-negative"));
        }
    }
    if let Some(tpm) = tpm_limit {
        if tpm < 0 {
            return Err(bad_request("tpm_limit must be non-negative"));
        }
    }
    if let Some(rpd) = rpd_limit {
        if rpd < 0 {
            return Err(bad_request("rpd_limit must be non-negative"));
        }
    }
    if let Some(tpd) = tpd_limit {
        if tpd < 0 {
            return Err(bad_request("tpd_limit must be non-negative"));
        }
    }
    Ok(())
}

fn default_base_url(provider_type: &str) -> &'static str {
    match provider_type {
        "openai" => "https://api.openai.com/v1",
        "anthropic" => "https://api.anthropic.com",
        "azure" => "https://YOUR_RESOURCE.openai.azure.com",
        _ => "https://api.openai.com/v1",
    }
}

fn parse_query(query: &str) -> HashMap<String, String> {
    query
        .split('&')
        .filter_map(|pair| {
            let mut parts = pair.splitn(2, '=');
            match (parts.next(), parts.next()) {
                (Some(k), Some(v)) => Some((k.to_string(), v.to_string())),
                _ => None,
            }
        })
        .collect()
}

// ============================================================
// Conversions
// ============================================================

impl From<Provider> for ProviderResponse {
    fn from(p: Provider) -> Self {
        Self {
            id: p.id,
            name: p.name,
            provider_type: p.provider_type,
            mode: p.mode,
            base_url: p.base_url,
            source: p.source,
            owner_id: p.owner_id,
            enabled: p.enabled,
            created_at: p.created_at,
            updated_at: p.updated_at,
        }
    }
}

impl From<Endpoint> for EndpointResponse {
    fn from(e: Endpoint) -> Self {
        Self {
            id: e.id,
            name: e.name,
            model: e.model,
            provider_id: e.provider_id,
            owner_id: e.owner_id,
            rpm_limit: e.rpm_limit,
            tpm_limit: e.tpm_limit,
            rpd_limit: e.rpd_limit,
            tpd_limit: e.tpd_limit,
            tpm_limit_monthly: e.tpm_limit_monthly,
            fallback_endpoint_id: e.fallback_endpoint_id,
            enabled: e.enabled,
            created_at: e.created_at,
            updated_at: e.updated_at,
        }
    }
}

impl From<ApiKey> for ApiKeyResponse {
    fn from(k: ApiKey) -> Self {
        Self {
            id: k.id,
            key_prefix: k.key_prefix,
            name: k.name,
            owner_id: k.owner_id,
            owner_type: k.owner_type,
            allowed_endpoint_ids: k.allowed_endpoint_ids,
            rpm_limit: k.rpm_limit,
            tpm_limit: k.tpm_limit,
            rpd_limit: k.rpd_limit,
            tpd_limit: k.tpd_limit,
            enabled: k.enabled,
            expires_at: k.expires_at,
            last_used_at: k.last_used_at,
            created_at: k.created_at,
            updated_at: k.updated_at,
        }
    }
}

impl From<ChatLog> for ChatLogResponse {
    fn from(l: ChatLog) -> Self {
        Self {
            request_id: l.request_id,
            api_key_id: l.api_key_id,
            organization_id: l.organization_id,
            team_id: l.team_id,
            model: l.model,
            provider: l.provider,
            endpoint_id: l.endpoint_id,
            is_streaming: l.is_streaming,
            tokens_in: l.tokens_in,
            tokens_out: l.tokens_out,
            tokens_total: l.tokens_total,
            // Convert microcents to USD
            cost_usd: l.cost_microcents.map(|c| c as f64 / 1_000_000.0),
            latency_ms: l.latency_ms,
            ttft_ms: l.ttft_ms,
            status: l.status,
            status_code: l.status_code.map(|c| c as i16),
            error_message: l.error_message,
            risk_level: l.risk_level,
            risk_types: l.risk_types,
            created_at: l.created_at,
        }
    }
}

impl From<ChatLogStats> for ChatLogStatsEntry {
    fn from(s: ChatLogStats) -> Self {
        Self {
            group_value: s.group_value,
            request_count: s.request_count,
            success_count: s.success_count,
            error_count: s.error_count,
            total_tokens_in: s.total_tokens_in,
            total_tokens_out: s.total_tokens_out,
            // Convert microcents to USD
            total_cost_usd: s.total_cost_microcents as f64 / 1_000_000.0,
            avg_latency_ms: s.avg_latency_ms,
            p95_latency_ms: s.p95_latency_ms,
        }
    }
}

impl From<PiiRule> for PiiRuleResponse {
    fn from(r: PiiRule) -> Self {
        Self {
            id: r.id,
            name: r.name,
            display_name: r.display_name,
            description: r.description,
            pattern: r.pattern,
            validator_name: r.validator_name,
            confidence: r.confidence.parse::<f64>().unwrap_or(0.95),
            mask_mode: r.mask_mode,
            mask_pattern: r.mask_pattern,
            category: r.category,
            risk_level: r.risk_level,
            is_builtin: r.is_builtin,
            is_enabled: r.is_enabled,
            priority: r.priority,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

impl From<SettingDefinition> for SettingDefinitionResponse {
    fn from(d: SettingDefinition) -> Self {
        Self {
            id: d.id,
            key: d.key,
            display_name: d.display_name,
            description: d.description,
            category: d.category,
            value_type: d.value_type.to_string(),
            default_value: d.default_value.as_json(),
            enum_values: d.enum_values,
            allowed_scopes: d.allowed_scopes,
            is_sensitive: d.is_sensitive,
            is_readonly: d.is_readonly,
            is_enabled: d.is_enabled,
            created_at: d.created_at,
            updated_at: d.updated_at,
        }
    }
}

impl From<orthic_settings::AuditLogEntry> for SettingsAuditLogEntryResponse {
    fn from(e: orthic_settings::AuditLogEntry) -> Self {
        Self {
            id: e.id,
            setting_key: e.setting_key,
            scope: SettingScopeResponse {
                scope_type: e.scope.clone(),
                id: e.scope_id,
            },
            action: e.action.to_string(),
            old_value: e.old_value,
            new_value: e.new_value,
            actor_id: e.actor_id,
            created_at: e.created_at,
        }
    }
}
