//! Task worker.

use super::TaskQueue;
use orthic_telemetry::info_;
use std::sync::Arc;

/// Worker configuration.
#[derive(Debug, Clone)]
pub struct WorkerConfig {
    pub concurrency: usize,
    pub poll_interval_ms: u64,
}

impl Default for WorkerConfig {
    fn default() -> Self {
        Self {
            concurrency: 4,
            poll_interval_ms: 100,
        }
    }
}

/// Task worker.
pub struct Worker {
    config: WorkerConfig,
    queue: Arc<TaskQueue>,
}

impl Worker {
    pub fn new(config: WorkerConfig, queue: Arc<TaskQueue>) -> Self {
        Self { config, queue }
    }

    /// Start the worker.
    pub async fn start(&self) {
        info_!(
            concurrency = self.config.concurrency,
            queue_len = self.queue.len(),
            "starting worker"
        );

        // TODO: spawn worker tasks
        // TODO: poll queue and execute tasks
    }
}
