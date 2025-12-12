//! Metrics collection middleware.

use crate::proxy::{BoxFuture, ProxyRequest, ProxyResponse, Stage};

pub struct MetricsMiddleware;

impl Stage for MetricsMiddleware {
    fn process(&self, req: ProxyRequest) -> BoxFuture<Result<ProxyRequest, ProxyResponse>> {
        Box::pin(async move {
            // TODO: record metrics
            // - request count
            // - latency histogram
            // - body size
            Ok(req)
        })
    }
}
