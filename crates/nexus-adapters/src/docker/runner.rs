//! Docker container runner.

use orthic_telemetry::debug_;

/// Docker runner configuration.
#[derive(Debug, Clone)]
pub struct DockerConfig {
    pub image: String,
    pub memory_limit: Option<String>,
    pub cpu_limit: Option<f64>,
    pub timeout_seconds: u64,
}

/// Docker container runner.
pub struct DockerRunner {
    config: DockerConfig,
}

impl DockerRunner {
    pub fn new(config: DockerConfig) -> Self {
        Self { config }
    }

    /// Get the configured image name.
    pub fn image(&self) -> &str {
        &self.config.image
    }

    /// Get the configured timeout in seconds.
    pub fn timeout_seconds(&self) -> u64 {
        self.config.timeout_seconds
    }

    /// Run code in a container.
    pub async fn run(&self, _code: &str) -> Result<String, String> {
        // TODO: implement Docker execution using self.config
        debug_!(
            image = %self.config.image,
            timeout = self.config.timeout_seconds,
            "running code in container"
        );
        Err("not implemented".into())
    }
}
