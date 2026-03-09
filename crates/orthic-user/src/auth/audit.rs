//! Authentication audit service.
//!
//! Provides centralized audit logging for authentication events:
//! - Login success/failure tracking
//! - Session lifecycle events
//! - MFA events
//! - Brute force detection
//! - Suspicious activity alerts

use chrono::{Duration, Utc};
use orthic_telemetry::warn_;
use std::net::IpAddr;
use std::sync::Arc;

use crate::error::AuthError;
use crate::store::{AuthAuditStore, CreateAuditLog, ListAuditLogsOptions};
use crate::types::{AuthAuditEvent, AuthAuditLog};

/// Audit service configuration.
#[derive(Debug, Clone)]
pub struct AuditConfig {
    /// Time window for counting failed login attempts (for brute force detection).
    pub failed_login_window: Duration,

    /// Maximum failed login attempts per user before triggering alert.
    pub max_failed_per_user: u32,

    /// Maximum failed login attempts per IP before triggering alert.
    pub max_failed_per_ip: u32,

    /// Retention period for audit logs (for cleanup).
    pub retention_days: u32,

    /// Whether to alert on login from new IP addresses.
    pub alert_on_new_ip: bool,

    /// Whether to alert on login from new devices.
    pub alert_on_new_device: bool,

    /// Number of days to consider an IP as "known".
    pub known_ip_window_days: u32,

    /// Whether to enable alerts.
    pub alerts_enabled: bool,
}

impl Default for AuditConfig {
    fn default() -> Self {
        Self {
            failed_login_window: Duration::minutes(15),
            max_failed_per_user: 5,
            max_failed_per_ip: 20,
            retention_days: 90,
            alert_on_new_ip: true,
            alert_on_new_device: true,
            known_ip_window_days: 30,
            alerts_enabled: true,
        }
    }
}

/// Request context for audit logging.
#[derive(Debug, Clone, Default)]
pub struct AuditContext {
    /// Client IP address.
    pub ip_address: Option<IpAddr>,

    /// User agent string.
    pub user_agent: Option<String>,

    /// Organization context.
    pub organization_id: Option<String>,
}

impl AuditContext {
    /// Create a new audit context.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the IP address.
    pub fn with_ip(mut self, ip: Option<IpAddr>) -> Self {
        self.ip_address = ip;
        self
    }

    /// Set the IP address from a string.
    pub fn with_ip_str(mut self, ip: Option<&str>) -> Self {
        self.ip_address = ip.and_then(|s| s.parse().ok());
        self
    }

    /// Set the user agent.
    pub fn with_user_agent(mut self, ua: Option<String>) -> Self {
        self.user_agent = ua;
        self
    }

    /// Set the organization ID.
    pub fn with_org(mut self, org_id: Option<String>) -> Self {
        self.organization_id = org_id;
        self
    }
}

/// Brute force detection result.
#[derive(Debug, Clone)]
pub struct BruteForceStatus {
    /// Whether brute force is detected.
    pub detected: bool,

    /// Number of recent failed attempts.
    pub attempt_count: i64,

    /// Threshold that was exceeded (if detected).
    pub threshold: u32,

    /// Whether this is IP-based detection.
    pub is_ip_based: bool,
}

/// Security alert severity level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertSeverity {
    /// Low severity - informational.
    Low,
    /// Medium severity - requires attention.
    Medium,
    /// High severity - immediate action recommended.
    High,
    /// Critical severity - immediate action required.
    Critical,
}

/// Type of security alert.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AlertType {
    /// Login from a new IP address.
    NewIpLogin,
    /// Login from a new device.
    NewDeviceLogin,
    /// Multiple failed login attempts.
    BruteForceAttempt,
    /// Suspicious activity pattern.
    SuspiciousActivity,
    /// Account locked due to failed attempts.
    AccountLocked,
    /// Password changed.
    PasswordChanged,
    /// MFA disabled.
    MfaDisabled,
    /// Session revoked by admin.
    SessionRevoked,
    /// Login at unusual time.
    UnusualTimeLogin,
    /// Concurrent sessions from different locations.
    ConcurrentLocationLogin,
}

/// Security alert for notification.
#[derive(Debug, Clone)]
pub struct SecurityAlert {
    /// Alert type.
    pub alert_type: AlertType,

    /// Severity level.
    pub severity: AlertSeverity,

    /// User ID affected.
    pub user_id: String,

    /// Description of the alert.
    pub description: String,

    /// Additional details.
    pub details: serde_json::Value,

    /// IP address involved (if any).
    pub ip_address: Option<IpAddr>,

    /// When the alert was generated.
    pub created_at: chrono::DateTime<chrono::Utc>,
}

impl SecurityAlert {
    /// Create a new security alert.
    pub fn new(
        alert_type: AlertType,
        severity: AlertSeverity,
        user_id: impl Into<String>,
        description: impl Into<String>,
    ) -> Self {
        Self {
            alert_type,
            severity,
            user_id: user_id.into(),
            description: description.into(),
            details: serde_json::json!({}),
            ip_address: None,
            created_at: Utc::now(),
        }
    }

    /// Add IP address to the alert.
    pub fn with_ip(mut self, ip: Option<IpAddr>) -> Self {
        self.ip_address = ip;
        self
    }

    /// Add details to the alert.
    pub fn with_details(mut self, details: serde_json::Value) -> Self {
        self.details = details;
        self
    }
}

/// Trait for handling security alerts.
///
/// Implement this trait to receive security alerts via email, Slack, webhook, etc.
#[async_trait::async_trait]
pub trait AlertHandler: Send + Sync {
    /// Handle a security alert.
    async fn handle(&self, alert: &SecurityAlert) -> Result<(), AuthError>;
}

/// No-op alert handler (for testing or when alerts are disabled).
pub struct NoopAlertHandler;

#[async_trait::async_trait]
impl AlertHandler for NoopAlertHandler {
    async fn handle(&self, _alert: &SecurityAlert) -> Result<(), AuthError> {
        Ok(())
    }
}

/// Login history entry for suspicious activity detection.
#[derive(Debug, Clone)]
pub struct LoginHistoryEntry {
    /// IP address.
    pub ip_address: IpAddr,
    /// User agent.
    pub user_agent: Option<String>,
    /// Login timestamp.
    pub timestamp: chrono::DateTime<chrono::Utc>,
}

/// Authentication audit service.
///
/// Provides audit logging and security monitoring for authentication events.
///
/// Uses trait objects for flexibility and to avoid generic parameters in AppState.
pub struct AuditService {
    store: Arc<dyn AuthAuditStore>,
    config: AuditConfig,
    alert_handler: Arc<dyn AlertHandler>,
}

impl AuditService {
    /// Create a new audit service without alerts.
    pub fn new(store: Arc<dyn AuthAuditStore>, config: AuditConfig) -> Self {
        Self {
            store,
            config,
            alert_handler: Arc::new(NoopAlertHandler),
        }
    }

    /// Create with default configuration.
    pub fn with_defaults(store: Arc<dyn AuthAuditStore>) -> Self {
        Self::new(store, AuditConfig::default())
    }

    /// Create a new audit service with a custom alert handler.
    pub fn with_alert_handler(
        store: Arc<dyn AuthAuditStore>,
        config: AuditConfig,
        alert_handler: Arc<dyn AlertHandler>,
    ) -> Self {
        Self {
            store,
            config,
            alert_handler,
        }
    }

    /// Get the configuration.
    pub fn config(&self) -> &AuditConfig {
        &self.config
    }

    // =========================================================================
    // Event Logging Methods
    // =========================================================================

    /// Log a successful login.
    pub async fn log_login_success(
        &self,
        user_id: &str,
        ctx: &AuditContext,
        details: serde_json::Value,
    ) -> Result<AuthAuditLog, AuthError> {
        self.log_event(AuthAuditEvent::LoginSuccess, Some(user_id), ctx, details)
            .await
    }

    /// Log a failed login attempt.
    pub async fn log_login_failed(
        &self,
        user_id: Option<&str>,
        ctx: &AuditContext,
        details: serde_json::Value,
    ) -> Result<AuthAuditLog, AuthError> {
        self.log_event(AuthAuditEvent::LoginFailed, user_id, ctx, details)
            .await
    }

    /// Log a logout event.
    pub async fn log_logout(
        &self,
        user_id: &str,
        ctx: &AuditContext,
        details: serde_json::Value,
    ) -> Result<AuthAuditLog, AuthError> {
        self.log_event(AuthAuditEvent::Logout, Some(user_id), ctx, details)
            .await
    }

    /// Log a token refresh event.
    pub async fn log_token_refresh(
        &self,
        user_id: &str,
        ctx: &AuditContext,
        details: serde_json::Value,
    ) -> Result<AuthAuditLog, AuthError> {
        self.log_event(AuthAuditEvent::TokenRefresh, Some(user_id), ctx, details)
            .await
    }

    /// Log a password change event.
    pub async fn log_password_change(
        &self,
        user_id: &str,
        ctx: &AuditContext,
    ) -> Result<AuthAuditLog, AuthError> {
        self.log_event(
            AuthAuditEvent::PasswordChange,
            Some(user_id),
            ctx,
            serde_json::json!({}),
        )
        .await
    }

    /// Log a password reset event.
    pub async fn log_password_reset(
        &self,
        user_id: &str,
        ctx: &AuditContext,
    ) -> Result<AuthAuditLog, AuthError> {
        self.log_event(
            AuthAuditEvent::PasswordReset,
            Some(user_id),
            ctx,
            serde_json::json!({}),
        )
        .await
    }

    /// Log MFA enabled event.
    pub async fn log_mfa_enabled(
        &self,
        user_id: &str,
        ctx: &AuditContext,
    ) -> Result<AuthAuditLog, AuthError> {
        self.log_event(
            AuthAuditEvent::MfaEnabled,
            Some(user_id),
            ctx,
            serde_json::json!({}),
        )
        .await
    }

    /// Log MFA disabled event.
    pub async fn log_mfa_disabled(
        &self,
        user_id: &str,
        ctx: &AuditContext,
    ) -> Result<AuthAuditLog, AuthError> {
        self.log_event(
            AuthAuditEvent::MfaDisabled,
            Some(user_id),
            ctx,
            serde_json::json!({}),
        )
        .await
    }

    /// Log session revoked event.
    pub async fn log_session_revoked(
        &self,
        user_id: &str,
        ctx: &AuditContext,
        session_id: &str,
        revoked_by: Option<&str>,
    ) -> Result<AuthAuditLog, AuthError> {
        self.log_event(
            AuthAuditEvent::SessionRevoked,
            Some(user_id),
            ctx,
            serde_json::json!({
                "session_id": session_id,
                "revoked_by": revoked_by,
            }),
        )
        .await
    }

    /// Log user locked event.
    pub async fn log_user_locked(
        &self,
        user_id: &str,
        ctx: &AuditContext,
        reason: &str,
        locked_by: Option<&str>,
    ) -> Result<AuthAuditLog, AuthError> {
        self.log_event(
            AuthAuditEvent::UserLocked,
            Some(user_id),
            ctx,
            serde_json::json!({
                "reason": reason,
                "locked_by": locked_by,
            }),
        )
        .await
    }

    /// Log user unlocked event.
    pub async fn log_user_unlocked(
        &self,
        user_id: &str,
        ctx: &AuditContext,
        unlocked_by: Option<&str>,
    ) -> Result<AuthAuditLog, AuthError> {
        self.log_event(
            AuthAuditEvent::UserUnlocked,
            Some(user_id),
            ctx,
            serde_json::json!({
                "unlocked_by": unlocked_by,
            }),
        )
        .await
    }

    /// Log SSO login event.
    pub async fn log_sso_login(
        &self,
        user_id: &str,
        ctx: &AuditContext,
        provider_id: &str,
    ) -> Result<AuthAuditLog, AuthError> {
        self.log_event(
            AuthAuditEvent::SsoLogin,
            Some(user_id),
            ctx,
            serde_json::json!({
                "provider_id": provider_id,
            }),
        )
        .await
    }

    /// Log social login event.
    pub async fn log_social_login(
        &self,
        user_id: &str,
        ctx: &AuditContext,
        provider: &str,
    ) -> Result<AuthAuditLog, AuthError> {
        self.log_event(
            AuthAuditEvent::SocialLogin,
            Some(user_id),
            ctx,
            serde_json::json!({
                "provider": provider,
            }),
        )
        .await
    }

    /// Log a generic authentication event.
    pub async fn log_event(
        &self,
        event_type: AuthAuditEvent,
        user_id: Option<&str>,
        ctx: &AuditContext,
        details: serde_json::Value,
    ) -> Result<AuthAuditLog, AuthError> {
        let log = CreateAuditLog {
            event_type,
            user_id: user_id.map(String::from),
            organization_id: ctx.organization_id.clone(),
            details,
            ip_address: ctx.ip_address,
            user_agent: ctx.user_agent.clone(),
        };

        self.store.create(log).await
    }

    // =========================================================================
    // Query Methods
    // =========================================================================

    /// Get an audit log by ID.
    pub async fn get_by_id(&self, id: &str) -> Result<Option<AuthAuditLog>, AuthError> {
        self.store.get_by_id(id).await
    }

    /// List audit logs with filtering.
    pub async fn list(
        &self,
        options: ListAuditLogsOptions,
    ) -> Result<Vec<AuthAuditLog>, AuthError> {
        self.store.list(options).await
    }

    /// Count audit logs matching filter.
    pub async fn count(&self, options: ListAuditLogsOptions) -> Result<i64, AuthError> {
        self.store.count(options).await
    }

    /// Get audit logs for a specific user.
    pub async fn get_user_logs(
        &self,
        user_id: &str,
        limit: i64,
    ) -> Result<Vec<AuthAuditLog>, AuthError> {
        self.store
            .list(ListAuditLogsOptions {
                user_id: Some(user_id.to_string()),
                limit,
                ..Default::default()
            })
            .await
    }

    // =========================================================================
    // Security Detection Methods
    // =========================================================================

    /// Check for brute force attack on a user account.
    pub async fn check_brute_force_user(
        &self,
        user_id: &str,
    ) -> Result<BruteForceStatus, AuthError> {
        let since = Utc::now() - self.config.failed_login_window;
        let count = self
            .store
            .count_recent_failed_logins(user_id, since)
            .await?;

        Ok(BruteForceStatus {
            detected: count >= self.config.max_failed_per_user as i64,
            attempt_count: count,
            threshold: self.config.max_failed_per_user,
            is_ip_based: false,
        })
    }

    /// Check for brute force attack from an IP address.
    pub async fn check_brute_force_ip(&self, ip: IpAddr) -> Result<BruteForceStatus, AuthError> {
        let since = Utc::now() - self.config.failed_login_window;
        let count = self
            .store
            .count_recent_failed_logins_by_ip(ip, since)
            .await?;

        Ok(BruteForceStatus {
            detected: count >= self.config.max_failed_per_ip as i64,
            attempt_count: count,
            threshold: self.config.max_failed_per_ip,
            is_ip_based: true,
        })
    }

    /// Check if login should be blocked due to brute force detection.
    ///
    /// Returns `Some(status)` if blocked, `None` if allowed.
    pub async fn should_block_login(
        &self,
        user_id: Option<&str>,
        ip: Option<IpAddr>,
    ) -> Result<Option<BruteForceStatus>, AuthError> {
        // Check user-based brute force
        if let Some(uid) = user_id {
            let status = self.check_brute_force_user(uid).await?;
            if status.detected {
                return Ok(Some(status));
            }
        }

        // Check IP-based brute force
        if let Some(addr) = ip {
            let status = self.check_brute_force_ip(addr).await?;
            if status.detected {
                return Ok(Some(status));
            }
        }

        Ok(None)
    }

    // =========================================================================
    // Suspicious Activity Detection
    // =========================================================================

    /// Check if an IP address is known (has successful logins in the past).
    pub async fn is_known_ip(&self, user_id: &str, ip: IpAddr) -> Result<bool, AuthError> {
        let since = Utc::now() - Duration::days(self.config.known_ip_window_days as i64);

        // Query for successful logins from this IP
        let logs = self
            .store
            .list(ListAuditLogsOptions {
                user_id: Some(user_id.to_string()),
                event_type: Some(AuthAuditEvent::LoginSuccess),
                ip_address: Some(ip),
                start_time: Some(since),
                limit: 1,
                ..Default::default()
            })
            .await?;

        Ok(!logs.is_empty())
    }

    /// Check if a user agent is known (has successful logins in the past).
    pub async fn is_known_device(
        &self,
        user_id: &str,
        user_agent: &str,
    ) -> Result<bool, AuthError> {
        let since = Utc::now() - Duration::days(self.config.known_ip_window_days as i64);

        // Query for successful logins with this exact user agent
        let logs = self
            .store
            .list(ListAuditLogsOptions {
                user_id: Some(user_id.to_string()),
                event_type: Some(AuthAuditEvent::LoginSuccess),
                user_agent: Some(user_agent.to_string()),
                start_time: Some(since),
                limit: 1, // Only need to know if at least one exists
                ..Default::default()
            })
            .await?;

        Ok(!logs.is_empty())
    }

    /// Analyze login for suspicious activity and generate alerts if needed.
    ///
    /// Call this after a successful login to check for anomalies.
    pub async fn analyze_login(
        &self,
        user_id: &str,
        ctx: &AuditContext,
    ) -> Result<Vec<SecurityAlert>, AuthError> {
        let mut alerts = Vec::new();

        if !self.config.alerts_enabled {
            return Ok(alerts);
        }

        // Check for new IP
        if self.config.alert_on_new_ip {
            if let Some(ip) = ctx.ip_address {
                if !self.is_known_ip(user_id, ip).await? {
                    let alert = SecurityAlert::new(
                        AlertType::NewIpLogin,
                        AlertSeverity::Medium,
                        user_id,
                        format!("Login from new IP address: {}", ip),
                    )
                    .with_ip(Some(ip))
                    .with_details(serde_json::json!({
                        "ip_address": ip.to_string(),
                        "user_agent": ctx.user_agent,
                    }));

                    // Send alert (best effort)
                    if let Err(e) = self.alert_handler.handle(&alert).await {
                        warn_!(error = %e, user_id = %user_id, alert_type = ?AlertType::NewIpLogin, "Failed to send security alert");
                    }
                    alerts.push(alert);
                }
            }
        }

        // Check for new device
        if self.config.alert_on_new_device {
            if let Some(ref ua) = ctx.user_agent {
                if !self.is_known_device(user_id, ua).await? {
                    let alert = SecurityAlert::new(
                        AlertType::NewDeviceLogin,
                        AlertSeverity::Low,
                        user_id,
                        "Login from new device detected",
                    )
                    .with_ip(ctx.ip_address)
                    .with_details(serde_json::json!({
                        "user_agent": ua,
                        "ip_address": ctx.ip_address.map(|ip| ip.to_string()),
                    }));

                    // Send alert (best effort)
                    if let Err(e) = self.alert_handler.handle(&alert).await {
                        warn_!(error = %e, user_id = %user_id, alert_type = ?AlertType::NewDeviceLogin, "Failed to send security alert");
                    }
                    alerts.push(alert);
                }
            }
        }

        Ok(alerts)
    }

    /// Send a brute force alert (best-effort, errors are logged but not propagated).
    pub async fn send_brute_force_alert(
        &self,
        user_id: &str,
        status: &BruteForceStatus,
        ctx: &AuditContext,
    ) {
        if !self.config.alerts_enabled {
            return;
        }

        let description = if status.is_ip_based {
            format!(
                "Multiple failed login attempts from IP: {} attempts",
                status.attempt_count
            )
        } else {
            format!(
                "Multiple failed login attempts for user: {} attempts",
                status.attempt_count
            )
        };

        let alert = SecurityAlert::new(
            AlertType::BruteForceAttempt,
            AlertSeverity::High,
            user_id,
            description,
        )
        .with_ip(ctx.ip_address)
        .with_details(serde_json::json!({
            "attempt_count": status.attempt_count,
            "threshold": status.threshold,
            "is_ip_based": status.is_ip_based,
            "user_agent": ctx.user_agent,
        }));

        // Best-effort: log errors but don't propagate
        if let Err(e) = self.alert_handler.handle(&alert).await {
            warn_!(error = %e, alert_type = ?alert.alert_type, "Failed to send security alert");
        }
    }

    /// Send an account locked alert (best-effort, errors are logged but not propagated).
    pub async fn send_account_locked_alert(&self, user_id: &str, reason: &str, ctx: &AuditContext) {
        if !self.config.alerts_enabled {
            return;
        }

        let alert = SecurityAlert::new(
            AlertType::AccountLocked,
            AlertSeverity::High,
            user_id,
            format!("Account locked: {}", reason),
        )
        .with_ip(ctx.ip_address)
        .with_details(serde_json::json!({
            "reason": reason,
            "user_agent": ctx.user_agent,
        }));

        // Best-effort: log errors but don't propagate
        if let Err(e) = self.alert_handler.handle(&alert).await {
            warn_!(error = %e, alert_type = ?alert.alert_type, "Failed to send security alert");
        }
    }

    /// Send a password changed alert (best-effort, errors are logged but not propagated).
    pub async fn send_password_changed_alert(&self, user_id: &str, ctx: &AuditContext) {
        if !self.config.alerts_enabled {
            return;
        }

        let alert = SecurityAlert::new(
            AlertType::PasswordChanged,
            AlertSeverity::Medium,
            user_id,
            "Password was changed",
        )
        .with_ip(ctx.ip_address)
        .with_details(serde_json::json!({
            "user_agent": ctx.user_agent,
        }));

        // Best-effort: log errors but don't propagate
        if let Err(e) = self.alert_handler.handle(&alert).await {
            warn_!(error = %e, alert_type = ?alert.alert_type, "Failed to send security alert");
        }
    }

    /// Send an MFA disabled alert (best-effort, errors are logged but not propagated).
    pub async fn send_mfa_disabled_alert(&self, user_id: &str, ctx: &AuditContext) {
        if !self.config.alerts_enabled {
            return;
        }

        let alert = SecurityAlert::new(
            AlertType::MfaDisabled,
            AlertSeverity::High,
            user_id,
            "Multi-factor authentication was disabled",
        )
        .with_ip(ctx.ip_address)
        .with_details(serde_json::json!({
            "user_agent": ctx.user_agent,
        }));

        // Best-effort: log errors but don't propagate
        if let Err(e) = self.alert_handler.handle(&alert).await {
            warn_!(error = %e, alert_type = ?alert.alert_type, "Failed to send security alert");
        }
    }

    /// Get recent login history for a user.
    ///
    /// Returns successful login entries with IP addresses. Entries without
    /// IP addresses are filtered out since they cannot be used for location
    /// or device tracking.
    pub async fn get_login_history(
        &self,
        user_id: &str,
        limit: i64,
    ) -> Result<Vec<LoginHistoryEntry>, AuthError> {
        let logs = self
            .store
            .list(ListAuditLogsOptions {
                user_id: Some(user_id.to_string()),
                event_type: Some(AuthAuditEvent::LoginSuccess),
                limit,
                ..Default::default()
            })
            .await?;

        Ok(logs
            .into_iter()
            .filter_map(|log| {
                log.ip_address.map(|ip| LoginHistoryEntry {
                    ip_address: ip,
                    user_agent: log.user_agent,
                    timestamp: log.created_at,
                })
            })
            .collect())
    }

    /// Get unique IPs used by a user in the past N days.
    ///
    /// Note: Queries up to 1000 login records. For users with very high
    /// login frequency, consider using pagination or a dedicated IP tracking table.
    pub async fn get_user_known_ips(
        &self,
        user_id: &str,
        days: i64,
    ) -> Result<Vec<IpAddr>, AuthError> {
        let since = Utc::now() - Duration::days(days);

        let logs = self
            .store
            .list(ListAuditLogsOptions {
                user_id: Some(user_id.to_string()),
                event_type: Some(AuthAuditEvent::LoginSuccess),
                start_time: Some(since),
                limit: 1000,
                ..Default::default()
            })
            .await?;

        let mut ips: Vec<IpAddr> = logs.into_iter().filter_map(|log| log.ip_address).collect();
        ips.sort();
        ips.dedup();

        Ok(ips)
    }

    // =========================================================================
    // Maintenance Methods
    // =========================================================================

    /// Clean up old audit logs based on retention policy.
    pub async fn cleanup_old_logs(&self) -> Result<i64, AuthError> {
        let cutoff = Utc::now() - Duration::days(self.config.retention_days as i64);
        self.store.delete_older_than(cutoff).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_audit_config_default() {
        let config = AuditConfig::default();
        assert_eq!(config.failed_login_window.num_minutes(), 15);
        assert_eq!(config.max_failed_per_user, 5);
        assert_eq!(config.max_failed_per_ip, 20);
        assert_eq!(config.retention_days, 90);
    }

    #[test]
    fn test_audit_context_builder() {
        let ctx = AuditContext::new()
            .with_ip_str(Some("192.168.1.1"))
            .with_user_agent(Some("Mozilla/5.0".to_string()))
            .with_org(Some("org_123".to_string()));

        assert_eq!(ctx.ip_address, Some("192.168.1.1".parse().unwrap()));
        assert_eq!(ctx.user_agent, Some("Mozilla/5.0".to_string()));
        assert_eq!(ctx.organization_id, Some("org_123".to_string()));
    }

    #[test]
    fn test_audit_context_invalid_ip() {
        let ctx = AuditContext::new().with_ip_str(Some("invalid-ip"));
        assert_eq!(ctx.ip_address, None);
    }

    #[test]
    fn test_brute_force_status() {
        let status = BruteForceStatus {
            detected: true,
            attempt_count: 10,
            threshold: 5,
            is_ip_based: false,
        };

        assert!(status.detected);
        assert_eq!(status.attempt_count, 10);
        assert_eq!(status.threshold, 5);
        assert!(!status.is_ip_based);
    }

    #[test]
    fn test_alert_severity_levels() {
        assert!(matches!(AlertSeverity::Low, AlertSeverity::Low));
        assert!(matches!(AlertSeverity::Medium, AlertSeverity::Medium));
        assert!(matches!(AlertSeverity::High, AlertSeverity::High));
        assert!(matches!(AlertSeverity::Critical, AlertSeverity::Critical));
    }

    #[test]
    fn test_alert_types() {
        assert_eq!(AlertType::NewIpLogin, AlertType::NewIpLogin);
        assert_eq!(AlertType::NewDeviceLogin, AlertType::NewDeviceLogin);
        assert_eq!(AlertType::BruteForceAttempt, AlertType::BruteForceAttempt);
        assert_eq!(AlertType::AccountLocked, AlertType::AccountLocked);
        assert_eq!(AlertType::PasswordChanged, AlertType::PasswordChanged);
        assert_eq!(AlertType::MfaDisabled, AlertType::MfaDisabled);
    }

    #[test]
    fn test_security_alert_creation() {
        let alert = SecurityAlert::new(
            AlertType::NewIpLogin,
            AlertSeverity::Medium,
            "usr_123",
            "Login from new IP",
        );

        assert_eq!(alert.alert_type, AlertType::NewIpLogin);
        assert_eq!(alert.severity, AlertSeverity::Medium);
        assert_eq!(alert.user_id, "usr_123");
        assert_eq!(alert.description, "Login from new IP");
        assert!(alert.ip_address.is_none());
    }

    #[test]
    fn test_security_alert_with_ip() {
        let ip: IpAddr = "192.168.1.1".parse().unwrap();
        let alert = SecurityAlert::new(
            AlertType::BruteForceAttempt,
            AlertSeverity::High,
            "usr_456",
            "Brute force detected",
        )
        .with_ip(Some(ip));

        assert_eq!(alert.ip_address, Some(ip));
    }

    #[test]
    fn test_security_alert_with_details() {
        let alert = SecurityAlert::new(
            AlertType::AccountLocked,
            AlertSeverity::Critical,
            "usr_789",
            "Account locked",
        )
        .with_details(serde_json::json!({
            "reason": "max_failed_attempts",
            "count": 5
        }));

        assert!(alert.details.get("reason").is_some());
        assert_eq!(alert.details["reason"], "max_failed_attempts");
        assert_eq!(alert.details["count"], 5);
    }

    #[test]
    fn test_audit_config_with_alert_settings() {
        let config = AuditConfig::default();
        assert!(config.alert_on_new_ip);
        assert!(config.alert_on_new_device);
        assert!(config.alerts_enabled);
        assert_eq!(config.known_ip_window_days, 30);
    }

    #[test]
    fn test_login_history_entry() {
        let entry = LoginHistoryEntry {
            ip_address: "10.0.0.1".parse().unwrap(),
            user_agent: Some("Chrome/120".to_string()),
            timestamp: Utc::now(),
        };

        assert_eq!(entry.ip_address.to_string(), "10.0.0.1");
        assert_eq!(entry.user_agent, Some("Chrome/120".to_string()));
    }
}
