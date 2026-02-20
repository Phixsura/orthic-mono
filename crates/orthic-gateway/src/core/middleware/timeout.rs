//! Request timeout middleware.

use super::super::proxy::{BoxFuture, ProxyRequest, ProxyResponse, Stage};
use std::time::Duration;

pub struct TimeoutMiddleware {
    timeout: Duration,
}

impl TimeoutMiddleware {
    pub fn new(timeout: Duration) -> Self {
        Self { timeout }
    }
}

impl Stage for TimeoutMiddleware {
    fn process(&self, mut req: ProxyRequest) -> BoxFuture<Result<ProxyRequest, ProxyResponse>> {
        let timeout_ms = self.timeout.as_millis().to_string();
        Box::pin(async move {
            req.set_metadata("timeout_ms", timeout_ms);
            Ok(req)
        })
    }
}
