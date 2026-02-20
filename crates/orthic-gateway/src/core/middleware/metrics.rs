//! Metrics collection middleware.

use super::super::proxy::{BoxFuture, ProxyRequest, ProxyResponse, Stage};

pub struct MetricsMiddleware;

impl Stage for MetricsMiddleware {
    fn process(&self, req: ProxyRequest) -> BoxFuture<Result<ProxyRequest, ProxyResponse>> {
        Box::pin(async move {
            // Metrics are recorded in EnterpriseHooks (hooks.rs) where full context is available.
            // This middleware is a pass-through placeholder for future per-request metrics.
            Ok(req)
        })
    }
}
