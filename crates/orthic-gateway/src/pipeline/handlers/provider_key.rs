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
                // No auth context, skip key selection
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
