//! Request logging middleware.

use crate::proxy::{BoxFuture, ProxyRequest, ProxyResponse, Stage};

pub struct LoggingMiddleware;

impl Stage for LoggingMiddleware {
    fn process(&self, req: ProxyRequest) -> BoxFuture<Result<ProxyRequest, ProxyResponse>> {
        Box::pin(async move {
            tracing::info!(
                method = %req.method,
                uri = %req.uri,
                "request"
            );
            Ok(req)
        })
    }
}
