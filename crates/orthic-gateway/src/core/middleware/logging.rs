//! Request logging middleware.

use super::super::proxy::{BoxFuture, ProxyRequest, ProxyResponse, Stage};
use orthic_telemetry::info_;

pub struct LoggingMiddleware;

impl Stage for LoggingMiddleware {
    fn process(&self, req: ProxyRequest) -> BoxFuture<Result<ProxyRequest, ProxyResponse>> {
        Box::pin(async move {
            info_!(method = %req.method, uri = %req.uri, "request");
            Ok(req)
        })
    }
}
