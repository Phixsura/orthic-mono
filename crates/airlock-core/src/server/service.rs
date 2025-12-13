//! Proxy service.

use super::handler::{self, BoxBody};
use airlock_providers::ProviderRegistry;
use bytes::Bytes;
use http::{header::HeaderValue, Method, Request, Response};
use http_body_util::{BodyExt, Full};
use orthic_common::LogId;
use orthic_telemetry::{debug_, info_span_, warn_};
use std::sync::Arc;
use tracing::Instrument;
use uuid::Uuid;

pub struct ProxyService {
    providers: Arc<ProviderRegistry>,
}

impl ProxyService {
    pub fn new(providers: ProviderRegistry) -> Self {
        Self {
            providers: Arc::new(providers),
        }
    }

    /// Entry point for HTTP requests. Creates trace_id/logid span that propagates
    /// to all downstream calls (provider requests, spawned tasks, etc.).
    pub async fn handle(
        &self,
        req: Request<hyper::body::Incoming>,
    ) -> Result<Response<BoxBody>, hyper::Error> {
        // Generate identifiers for this request chain
        let trace_id = Uuid::new_v4().to_string();
        let logid = LogId::new();
        let span = info_span_!("request", trace_id = %trace_id, logid = %logid);

        let path = req.uri().path().to_string();
        let method = req.method().clone();

        debug_!(method = %method, path = %path, "incoming request");

        // Process request within trace span
        let mut response = async {
            match (method.clone(), path.as_str()) {
                (Method::GET, "/health") => Ok(handler::health()),
                (Method::POST, "/v1/chat/completions") => self.chat(req).await,
                _ => Ok(handler::not_found()),
            }
        }
        .instrument(span)
        .await?;

        // Add trace headers to response for client debugging
        if let Ok(v) = HeaderValue::from_str(&trace_id) {
            response.headers_mut().insert("X-Trace-Id", v);
        }
        if let Ok(v) = HeaderValue::from_str(logid.as_str()) {
            response.headers_mut().insert("X-Log-Id", v);
        }

        Ok(response)
    }

    async fn chat(
        &self,
        req: Request<hyper::body::Incoming>,
    ) -> Result<Response<BoxBody>, hyper::Error> {
        let body = match req.collect().await {
            Ok(b) => b.to_bytes(),
            Err(e) => {
                warn_!(error = %e, "failed to read request body");
                return Ok(handler::error(
                    http::StatusCode::BAD_REQUEST,
                    "invalid request body",
                ));
            }
        };

        // TODO: parse request, route to provider, return response
        let _ = body;

        debug_!(
            provider_count = self.providers.list().len(),
            "processing chat request"
        );

        Ok(Response::builder()
            .status(200)
            .header("content-type", "application/json")
            .body(Full::new(Bytes::from(r#"{"status":"not implemented"}"#)))
            .unwrap())
    }
}
