//! Alert management service.

use orthic_storage::{AlertHistoryEntry, AlertRule, AlertRuleChangeset, Store};

use crate::error::ConsoleResult;

/// Alert management service.
#[derive(Clone)]
pub struct AlertService {
    store: Store,
}

impl AlertService {
    pub fn new(store: Store) -> Self {
        Self { store }
    }

    /// List alert rules for a workspace.
    pub async fn list_rules(
        &self,
        workspace_id: &str,
        page: i64,
        per_page: i64,
    ) -> ConsoleResult<(Vec<AlertRule>, i64)> {
        self.store
            .list_alert_rules(workspace_id, page, per_page)
            .await
            .map_err(super::map_storage_error)
    }

    /// Create a new alert rule.
    #[allow(clippy::too_many_arguments)]
    pub async fn create_rule(
        &self,
        workspace_id: &str,
        organization_id: &str,
        name: &str,
        metric: &str,
        condition: &str,
        threshold: f64,
        period: Option<&str>,
        channels: Option<&[String]>,
        webhook_url: Option<&str>,
    ) -> ConsoleResult<AlertRule> {
        self.store
            .create_alert_rule(
                workspace_id,
                organization_id,
                name,
                metric,
                condition,
                threshold,
                period,
                channels,
                webhook_url,
            )
            .await
            .map_err(super::map_storage_error)
    }

    /// Update an existing alert rule.
    pub async fn update_rule(
        &self,
        workspace_id: &str,
        id: &str,
        changeset: AlertRuleChangeset,
    ) -> ConsoleResult<AlertRule> {
        self.store
            .update_alert_rule(workspace_id, id, changeset)
            .await
            .map_err(super::map_storage_error)
    }

    /// Delete an alert rule.
    pub async fn delete_rule(
        &self,
        workspace_id: &str,
        id: &str,
    ) -> ConsoleResult<()> {
        self.store
            .delete_alert_rule(workspace_id, id)
            .await
            .map_err(super::map_storage_error)
    }

    /// List alert history.
    pub async fn list_history(
        &self,
        workspace_id: &str,
        status_filter: Option<&str>,
        page: i64,
        per_page: i64,
    ) -> ConsoleResult<(Vec<AlertHistoryEntry>, i64)> {
        self.store
            .list_alert_history(workspace_id, status_filter, page, per_page)
            .await
            .map_err(super::map_storage_error)
    }
}
