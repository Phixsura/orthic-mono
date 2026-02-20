//! Alert notification system for budget and cost alerts.
//!
//! Provides multi-channel alert delivery (webhook, Slack) with
//! cooldown-based deduplication to avoid alert fatigue.

mod notifier;

pub use notifier::{AlertEvent, AlertNotifier, AlertSeverity};
