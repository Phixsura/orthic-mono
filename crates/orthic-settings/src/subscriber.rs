//! Hot-reload subscriber for settings.
//!
//! Provides mechanisms to detect and react to settings changes:
//! - Redis Pub/Sub for real-time notifications (feature-gated)
//! - Polling-based fallback for environments without Redis

use crate::cache::CachedSettingsStore;
use crate::store::SettingsStore;
use crate::types::SettingChangedEvent;
use chrono::{DateTime, Utc};
#[cfg(not(feature = "redis"))]
use orthic_telemetry::{debug_, error_, info_};
#[cfg(feature = "redis")]
use orthic_telemetry::{debug_, error_, info_, warn_};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::broadcast;
use tokio::task::JoinHandle;

/// Configuration for the settings reloader.
#[derive(Debug, Clone)]
pub struct ReloaderConfig {
    /// Polling interval when Redis is unavailable
    pub polling_interval: Duration,
    /// Redis channel name for notifications
    pub redis_channel: String,
    /// Whether to auto-invalidate cache on changes
    pub auto_invalidate_cache: bool,
    /// Reconnect delay for Redis on error
    pub reconnect_delay: Duration,
}

impl Default for ReloaderConfig {
    fn default() -> Self {
        Self {
            polling_interval: Duration::from_secs(60),
            redis_channel: "settings:changed".to_string(),
            auto_invalidate_cache: true,
            reconnect_delay: Duration::from_secs(5),
        }
    }
}

impl ReloaderConfig {
    /// Creates a config with a custom polling interval.
    pub fn with_polling_interval(interval: Duration) -> Self {
        Self {
            polling_interval: interval,
            ..Default::default()
        }
    }

    /// Sets the Redis channel name.
    pub fn redis_channel(mut self, channel: impl Into<String>) -> Self {
        self.redis_channel = channel.into();
        self
    }
}

/// Hot-reload manager for settings.
///
/// Monitors for settings changes and broadcasts events to subscribers.
/// Supports both Redis Pub/Sub and polling-based detection.
///
/// # Example
///
/// ```rust,ignore
/// use orthic_settings::{SettingsReloader, ReloaderConfig};
/// use std::sync::Arc;
///
/// let reloader = Arc::new(SettingsReloader::new(cached_store, ReloaderConfig::default()));
///
/// // Start polling-based reload
/// reloader.clone().spawn_polling();
///
/// // Subscribe to change events
/// let mut rx = reloader.subscribe();
/// tokio::spawn(async move {
///     while let Ok(event) = rx.recv().await {
///         println!("Setting changed: {}", event.key);
///     }
/// });
/// ```
pub struct SettingsReloader<S: SettingsStore> {
    store: Arc<CachedSettingsStore<S>>,
    config: ReloaderConfig,
    event_tx: broadcast::Sender<SettingChangedEvent>,
}

impl<S: SettingsStore + 'static> SettingsReloader<S> {
    /// Creates a new reloader.
    pub fn new(store: Arc<CachedSettingsStore<S>>, config: ReloaderConfig) -> Self {
        let (tx, _) = broadcast::channel(256);
        Self {
            store,
            config,
            event_tx: tx,
        }
    }

    /// Returns a reference to the underlying store.
    pub fn store(&self) -> &Arc<CachedSettingsStore<S>> {
        &self.store
    }

    /// Subscribes to setting change events.
    ///
    /// Returns a receiver that will receive all setting changes detected
    /// by the reloader (from polling or Redis Pub/Sub).
    pub fn subscribe(&self) -> broadcast::Receiver<SettingChangedEvent> {
        self.event_tx.subscribe()
    }

    /// Manually triggers a cache invalidation for a key.
    pub async fn invalidate(&self, key: &str) {
        self.store.invalidate_key(key).await;
    }

    /// Manually triggers a full cache invalidation.
    pub async fn invalidate_all(&self) {
        self.store.invalidate_all().await;
    }

    /// Spawns a polling-based reload task.
    ///
    /// This periodically checks for changes by querying the database
    /// and invalidates the cache when changes are detected.
    pub fn spawn_polling(self: Arc<Self>) -> JoinHandle<()> {
        let interval = self.config.polling_interval;
        let auto_invalidate = self.config.auto_invalidate_cache;

        info_!(
            interval_secs = interval.as_secs(),
            "Starting polling-based settings reloader"
        );

        tokio::spawn(async move {
            let mut last_check = Utc::now();

            loop {
                tokio::time::sleep(interval).await;

                match self.check_and_reload(last_check, auto_invalidate).await {
                    Ok(new_timestamp) => {
                        last_check = new_timestamp;
                    }
                    Err(e) => {
                        error_!(error = %e, "Failed to check for setting changes");
                    }
                }
            }
        })
    }

    /// Checks for changes since `since` and reloads if necessary.
    async fn check_and_reload(
        &self,
        since: DateTime<Utc>,
        auto_invalidate: bool,
    ) -> crate::error::Result<DateTime<Utc>> {
        // Check for changes
        let events = self.store.inner().get_changed_since(since).await?;

        if events.is_empty() {
            return Ok(since);
        }

        info_!(count = events.len(), "Detected setting changes");

        // Process each change
        for event in &events {
            debug_!(
                key = %event.key,
                scope = %event.scope,
                action = %event.action,
                "Processing setting change"
            );

            // Invalidate cache if enabled
            if auto_invalidate {
                self.store.invalidate_key(&event.key).await;
            }

            // Broadcast event
            if self.event_tx.send(event.clone()).is_err() {
                // No receivers, that's okay
            }
        }

        // Return the latest timestamp
        let latest = events
            .iter()
            .map(|e| e.timestamp)
            .max()
            .unwrap_or(since);

        Ok(latest)
    }

    /// Spawns a Redis Pub/Sub listener for real-time notifications.
    ///
    /// This is more efficient than polling as it receives notifications
    /// immediately when changes occur.
    #[cfg(feature = "redis")]
    pub fn spawn_redis_listener(
        self: Arc<Self>,
        redis_client: redis::Client,
    ) -> JoinHandle<()> {
        let channel = self.config.redis_channel.clone();
        let reconnect_delay = self.config.reconnect_delay;
        let auto_invalidate = self.config.auto_invalidate_cache;

        info_!(channel = %channel, "Starting Redis Pub/Sub settings reloader");

        tokio::spawn(async move {
            loop {
                match Self::run_redis_subscriber(
                    &self,
                    &redis_client,
                    &channel,
                    auto_invalidate,
                ).await {
                    Ok(()) => {
                        info_!("Redis subscriber exited normally");
                        break;
                    }
                    Err(e) => {
                        error_!(
                            error = %e,
                            reconnect_delay_secs = reconnect_delay.as_secs(),
                            "Redis subscriber error, reconnecting..."
                        );
                        tokio::time::sleep(reconnect_delay).await;
                    }
                }
            }
        })
    }

    #[cfg(feature = "redis")]
    async fn run_redis_subscriber(
        &self,
        client: &redis::Client,
        channel: &str,
        auto_invalidate: bool,
    ) -> Result<(), redis::RedisError> {
        use futures_util::StreamExt;

        let mut pubsub = client.get_async_pubsub().await?;
        pubsub.subscribe(channel).await?;

        info_!(channel = %channel, "Subscribed to Redis channel");

        let mut stream = pubsub.on_message();
        while let Some(msg) = stream.next().await {
            let payload: String = msg.get_payload().unwrap_or_default();

            debug_!(payload = %payload, "Received Redis notification");

            // Try to parse as SettingChangedEvent
            match serde_json::from_str::<SettingChangedEvent>(&payload) {
                Ok(event) => {
                    info_!(
                        key = %event.key,
                        scope = %event.scope,
                        action = %event.action,
                        "Received setting change via Redis"
                    );

                    // Invalidate cache if enabled
                    if auto_invalidate {
                        self.store.invalidate_key(&event.key).await;
                    }

                    // Broadcast event
                    if self.event_tx.send(event).is_err() {
                        // No receivers
                    }
                }
                Err(e) => {
                    warn_!(
                        error = %e,
                        payload = %payload,
                        "Failed to parse Redis notification"
                    );

                    // Try simple key-only format: "pii.action"
                    if !payload.is_empty() && !payload.starts_with('{') {
                        if auto_invalidate {
                            self.store.invalidate_key(&payload).await;
                        }
                    }
                }
            }
        }

        Ok(())
    }

    /// Publishes a change notification to Redis.
    ///
    /// Call this after making a change to notify other instances.
    #[cfg(feature = "redis")]
    pub async fn publish_change(
        &self,
        client: &redis::Client,
        event: &SettingChangedEvent,
    ) -> Result<(), redis::RedisError> {
        use redis::AsyncCommands;

        let mut conn = client.get_multiplexed_async_connection().await?;
        let payload = serde_json::to_string(event).unwrap_or_default();

        conn.publish::<_, _, ()>(&self.config.redis_channel, payload).await?;

        debug_!(
            key = %event.key,
            channel = %self.config.redis_channel,
            "Published setting change to Redis"
        );

        Ok(())
    }
}

/// Helper for creating a callback-based subscriber.
///
/// Simpler alternative to using broadcast channels.
pub struct ChangeCallback {
    callback: Box<dyn Fn(SettingChangedEvent) + Send + Sync>,
}

impl ChangeCallback {
    /// Creates a new callback.
    pub fn new<F>(f: F) -> Self
    where
        F: Fn(SettingChangedEvent) + Send + Sync + 'static,
    {
        Self {
            callback: Box::new(f),
        }
    }

    /// Invokes the callback.
    pub fn invoke(&self, event: SettingChangedEvent) {
        (self.callback)(event);
    }
}

/// Spawns a task that forwards broadcast events to a callback.
pub fn spawn_callback_handler<S: SettingsStore + 'static>(
    reloader: &Arc<SettingsReloader<S>>,
    callback: ChangeCallback,
) -> JoinHandle<()> {
    let mut rx = reloader.subscribe();

    tokio::spawn(async move {
        while let Ok(event) = rx.recv().await {
            callback.invoke(event);
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_reloader_config() {
        let config = ReloaderConfig::default();
        assert_eq!(config.polling_interval, Duration::from_secs(60));
        assert_eq!(config.redis_channel, "settings:changed");

        let config = ReloaderConfig::with_polling_interval(Duration::from_secs(30))
            .redis_channel("my:channel");
        assert_eq!(config.polling_interval, Duration::from_secs(30));
        assert_eq!(config.redis_channel, "my:channel");
    }
}
