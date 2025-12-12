//! Proxy service.

use super::handler::{self, BoxBody};
use airlock_providers::{ChatRequest, ProviderError, ProviderRegistry};
use bytes::Bytes;
use futures::StreamExt;
use http::{header::HeaderValue, Method, Request, Response, StatusCode};
use http_body_util::BodyExt;
use hyper::body::Frame;
use orthic_common::LogId;
use orthic_telemetry::{debug_, info_span_, warn_};
use std::convert::Infallible;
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
    ) -> Result<Response<BoxBody>, Infallible> {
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
                (Method::GET, "/health") => handler::health(),
                (Method::POST, "/v1/chat/completions") => self.chat(req).await,
                _ => handler::not_found(),
            }
        }
        .instrument(span)
        .await;

        // Add trace headers to response for client debugging
        if let Ok(v) = HeaderValue::from_str(&trace_id) {
            response.headers_mut().insert("X-Trace-Id", v);
        }
        if let Ok(v) = HeaderValue::from_str(logid.as_str()) {
            response.headers_mut().insert("X-Log-Id", v);
        }

        Ok(response)
    }

    async fn chat(&self, req: Request<hyper::body::Incoming>) -> Response<BoxBody> {
        let body = match req.collect().await {
            Ok(b) => b.to_bytes(),
            Err(e) => {
                warn_!(error = %e, "failed to read request body");
                return handler::error(StatusCode::BAD_REQUEST, "invalid request body");
            }
        };

        let chat_req: ChatRequest = match serde_json::from_slice(&body) {
            Ok(r) => r,
            Err(e) => {
                warn_!(error = %e, "invalid request body");
                return handler::error(StatusCode::BAD_REQUEST, &e.to_string());
            }
        };

        debug_!(model = %chat_req.model, stream = chat_req.stream, "chat request");

        if chat_req.stream {
            self.chat_stream(chat_req).await
        } else {
            self.chat_non_stream(chat_req).await
        }
    }

    async fn chat_non_stream(&self, chat_req: ChatRequest) -> Response<BoxBody> {
        match self.providers.chat(&chat_req).await {
            Ok(resp) => {
                let body = serde_json::to_vec(&resp).unwrap_or_default();
                Response::builder()
                    .status(200)
                    .header("content-type", "application/json")
                    .body(handler::full(body))
                    .unwrap()
            }
            Err(e) => Self::error_response(&e),
        }
    }

    async fn chat_stream(&self, chat_req: ChatRequest) -> Response<BoxBody> {
        match self.providers.chat_stream(&chat_req).await {
            Ok(upstream) => {
                // Transform provider stream to infallible stream
                // Errors are logged but converted to empty frames to keep connection alive
                let stream = upstream.map(|result| {
                    let frame: Result<Frame<Bytes>, Infallible> = match result {
                        Ok(bytes) => Ok(Frame::data(bytes)),
                        Err(e) => {
                            warn_!(error = %e, "stream error");
                            // Send error as SSE data
                            let err_data = format!("data: {{\"error\":\"{}\"}}\n\n", e);
                            Ok(Frame::data(Bytes::from(err_data)))
                        }
                    };
                    frame
                });

                Response::builder()
                    .status(200)
                    .header("content-type", "text/event-stream")
                    .header("cache-control", "no-cache")
                    .header("connection", "keep-alive")
                    .body(handler::stream(stream))
                    .unwrap()
            }
            Err(e) => Self::error_response(&e),
        }
    }

    fn error_response(e: &ProviderError) -> Response<BoxBody> {
        let (status, msg) = match e {
            ProviderError::Auth(s) => (StatusCode::UNAUTHORIZED, s.as_str()),
            ProviderError::RateLimited => (StatusCode::TOO_MANY_REQUESTS, "rate limited"),
            ProviderError::Timeout => (StatusCode::GATEWAY_TIMEOUT, "timeout"),
            ProviderError::Unavailable(s) => (StatusCode::SERVICE_UNAVAILABLE, s.as_str()),
            ProviderError::Request(s) => (StatusCode::BAD_GATEWAY, s.as_str()),
        };
        warn_!(error = %e, "provider error");
        handler::error(status, msg)
    }
}
