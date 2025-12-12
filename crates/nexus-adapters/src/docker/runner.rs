//! Docker container runner.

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

    /// Run code in a container.
    pub async fn run(&self, _code: &str) -> Result<String, String> {
        // TODO: implement Docker execution
        Err("not implemented".into())
    }
}
