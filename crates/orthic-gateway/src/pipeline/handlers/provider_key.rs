//! Provider Key selection handler.
//!
//! Selects a specific ProviderKey when multi-key rotation is enabled.

use crate::pipeline::dag::{Handler, OrthicError, PipelineContext};
use crate::quota::QuotaChecker;
use crate::routing::ProviderKeySelector;
use async_trait::async_trait;
use orthic_telemetry::{debug_, info_, warn_};
use std::sync::Arc;

/// Handler for selecting a ProviderKey when multi-key is enabled.
///
/// This handler runs after AuthHandler and before forwarding.
/// It checks if the provider has multiple keys configured and selects one
/// based on the provider's key_selection_mode.
pub struct ProviderKeyHandler {
    selector: Arc<ProviderKeySelector>,
    quota: QuotaChecker,
}

impl ProviderKeyHandler {
    /// Create a new provider key handler.
    pub fn new(selector: Arc<ProviderKeySelector>, quota: QuotaChecker) -> Self {
        Self { selector, quota }
    }
}

#[async_trait]
impl Handler<PipelineContext> for ProviderKeyHandler {
    fn name(&self) -> &'static str {
        "provider_key"
    }

    async fn handle(&self, ctx: &PipelineContext) -> Result<(), OrthicError> {
        let auth = match ctx.auth() {
            Some(auth) => auth,
            None => {
                debug_!(logid = %ctx.logid, "no auth context, skipping provider key selection");
                return Ok(());
            }
        };

        // Check if provider has key_selection_mode set (None means use provider's own API key)
        if auth.provider.key_selection_mode.is_none() {
            debug_!(
                logid = %ctx.logid,
                provider_id = %auth.provider.id,
                "no key_selection_mode, using provider API key"
            );
            return Ok(());
        }

        // Get key selection mode from provider
        let selection_mode = auth.provider.key_selection();

        debug_!(
            logid = %ctx.logid,
            provider_id = %auth.provider.id,
            selection_mode = ?selection_mode,
            "selecting provider key"
        );

        // Select a key with quota awareness
        let selected_key = self
            .selector
            .select_with_quota(&auth.provider.id, selection_mode, &self.quota)
            .await;

        match selected_key {
            Some(key) => {
                info_!(
                    logid = %ctx.logid,
                    provider_id = %auth.provider.id,
                    key_id = %key.id,
                    key_name = %key.name,
                    selection_mode = %selection_mode.as_str(),
                    "provider key selected"
                );

                // Store selected key in extension for downstream handlers
                // Note: We cannot update auth (OnceLock), so we use extension instead.
                // Downstream code should check extension first, then auth.selected_provider_key.
                ctx.insert("selected_provider_key", key);
            }
            None => {
                warn_!(
                    logid = %ctx.logid,
                    provider_id = %auth.provider.id,
                    selection_mode = %selection_mode.as_str(),
                    "no available provider keys, falling back to provider API key"
                );
                // Fall back to provider's own API key (selected_provider_key remains None)
            }
        }

        Ok(())
    }
}

/// Get the selected provider key from context.
///
/// Checks extension first (set by ProviderKeyHandler after auth),
/// then falls back to auth.selected_provider_key (set in fallback path).
pub fn get_selected_provider_key(ctx: &PipelineContext) -> Option<orthic_storage::ProviderKey> {
    // First check extension (set by ProviderKeyHandler)
    if let Some(key) = ctx.get::<orthic_storage::ProviderKey>("selected_provider_key") {
        return Some(key);
    }
    // Fall back to auth context (set in fallback path)
    ctx.auth().and_then(|a| a.selected_provider_key.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::dag::PipelineContext;
    use crate::pipeline::handlers::test_helpers;
    use chrono::Utc;
    use rust_decimal::Decimal;

    /// Build a minimal test ProviderKey for extension storage tests.
    fn test_provider_key() -> orthic_storage::ProviderKey {
        let now = Utc::now();
        orthic_storage::ProviderKey {
            id: "pk_test_001".to_string(),
            provider_id: "prov_test_001".to_string(),
            workspace_id: "ws_test_001".to_string(),
            organization_id: "org_test_001".to_string(),
            name: "test-key-1".to_string(),
            description: None,
            encrypted_key: "enc_test".to_string(),
            key_nonce: "nonce_test".to_string(),
            key_prefix: Some("sk-test".to_string()),
            enabled: true,
            weight: 100,
            priority: 0,
            rate_limit_rpm: None,
            rate_limit_tpm: None,
            rate_limit_rpd: None,
            rate_limit_tpd: None,
            max_cost_usd: None,
            current_cost_usd: Decimal::ZERO,
            cost_reset_at: None,
            health_status: "healthy".to_string(),
            last_used_at: None,
            last_error: None,
            error_count: 0,
            consecutive_failures: 0,
            creator_id: Some("user_test_001".to_string()),
            created_at: now,
            updated_at: now,
            rotated_at: None,
        }
    }

    #[test]
    fn test_context_auth_not_set_skips_selection() {
        // When auth is None, handler returns Ok(()) immediately
        let ctx = PipelineContext::new("test-pk-no-auth");
        assert!(ctx.auth().is_none());
        // No selected_provider_key should be set
        assert!(get_selected_provider_key(&ctx).is_none());
    }

    #[test]
    fn test_key_selection_mode_none_skips_selection() {
        // When provider.key_selection_mode is None, handler returns Ok(())
        let ctx = PipelineContext::new("test-pk-no-mode");
        let auth = test_helpers::test_auth_context();
        assert!(auth.provider.key_selection_mode.is_none());
        ctx.set_auth(auth);
        // No selected_provider_key should be set
        assert!(get_selected_provider_key(&ctx).is_none());
    }

    #[test]
    fn test_extension_storage_and_retrieval() {
        // Verify that inserting a ProviderKey via extension works
        let ctx = PipelineContext::new("test-pk-extension");
        let key = test_provider_key();
        ctx.insert("selected_provider_key", key.clone());

        let retrieved = get_selected_provider_key(&ctx);
        assert!(retrieved.is_some());
        let retrieved = retrieved.unwrap();
        assert_eq!(retrieved.id, "pk_test_001");
        assert_eq!(retrieved.name, "test-key-1");
    }

    #[test]
    fn test_get_selected_provider_key_prefers_extension() {
        // Extension should take precedence over auth.selected_provider_key
        let ctx = PipelineContext::new("test-pk-precedence");

        let mut auth = test_helpers::test_auth_context();
        let mut auth_key = test_provider_key();
        auth_key.id = "pk_from_auth".to_string();
        auth_key.name = "from-auth".to_string();
        auth.selected_provider_key = Some(auth_key);
        ctx.set_auth(auth);

        // Now insert a different key via extension
        let mut ext_key = test_provider_key();
        ext_key.id = "pk_from_ext".to_string();
        ext_key.name = "from-extension".to_string();
        ctx.insert("selected_provider_key", ext_key);

        // Extension should win
        let selected = get_selected_provider_key(&ctx).unwrap();
        assert_eq!(selected.id, "pk_from_ext");
        assert_eq!(selected.name, "from-extension");
    }

    #[test]
    fn test_get_selected_provider_key_falls_back_to_auth() {
        // When no extension is set, falls back to auth.selected_provider_key
        let ctx = PipelineContext::new("test-pk-fallback");

        let mut auth = test_helpers::test_auth_context();
        let mut auth_key = test_provider_key();
        auth_key.id = "pk_from_auth".to_string();
        auth.selected_provider_key = Some(auth_key);
        ctx.set_auth(auth);

        let selected = get_selected_provider_key(&ctx).unwrap();
        assert_eq!(selected.id, "pk_from_auth");
    }

    #[test]
    fn test_get_selected_provider_key_returns_none_when_both_empty() {
        // When neither extension nor auth has a key, returns None
        let ctx = PipelineContext::new("test-pk-none");
        let auth = test_helpers::test_auth_context();
        assert!(auth.selected_provider_key.is_none());
        ctx.set_auth(auth);
        assert!(get_selected_provider_key(&ctx).is_none());
    }

    #[test]
    fn test_provider_key_selection_mode_parsing() {
        // Verify that key_selection_mode string maps to enum correctly
        let mut auth = test_helpers::test_auth_context();
        auth.provider.key_selection_mode = Some("round_robin".to_string());
        let mode = auth.provider.key_selection();
        assert_eq!(
            mode,
            orthic_storage::models::gateway::provider_keys::KeySelectionMode::RoundRobin
        );
    }

    #[test]
    fn test_provider_key_selection_mode_default() {
        // Default key_selection when mode is None
        let auth = test_helpers::test_auth_context();
        let mode = auth.provider.key_selection();
        // Default is Weighted
        assert_eq!(
            mode,
            orthic_storage::models::gateway::provider_keys::KeySelectionMode::Weighted
        );
    }
}
