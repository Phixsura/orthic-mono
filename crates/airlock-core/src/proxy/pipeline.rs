//! Request processing pipeline.

use super::{ProxyRequest, ProxyResponse};
use std::future::Future;
use std::pin::Pin;

pub type BoxFuture<T> = Pin<Box<dyn Future<Output = T> + Send>>;

/// Processing stage in the pipeline.
pub trait Stage: Send + Sync {
    fn process(&self, req: ProxyRequest) -> BoxFuture<Result<ProxyRequest, ProxyResponse>>;
}

/// Request processing pipeline.
pub struct Pipeline {
    stages: Vec<Box<dyn Stage>>,
}

impl Pipeline {
    pub fn new() -> Self {
        Self { stages: Vec::new() }
    }

    /// Add a stage to the pipeline (builder pattern).
    pub fn with_stage<S: Stage + 'static>(mut self, stage: S) -> Self {
        self.stages.push(Box::new(stage));
        self
    }

    pub async fn execute(&self, mut req: ProxyRequest) -> Result<ProxyRequest, ProxyResponse> {
        for stage in &self.stages {
            match stage.process(req).await {
                Ok(r) => req = r,
                Err(resp) => return Err(resp),
            }
        }
        Ok(req)
    }
}

impl Default for Pipeline {
    fn default() -> Self {
        Self::new()
    }
}
