//! Proxy service.

use super::handler::{self, BoxBody};
use airlock_providers::ProviderRegistry;
use bytes::Bytes;
use http::{Method, Request, Response};
use http_body_util::{BodyExt, Full};
use std::sync::Arc;

pub struct ProxyService {
    providers: Arc<ProviderRegistry>,
}

impl ProxyService {
    pub fn new(providers: ProviderRegistry) -> Self {
        Self {
            providers: Arc::new(providers),
        }
    }

    pub async fn handle(
        &self,
        req: Request<hyper::body::Incoming>,
    ) -> Result<Response<BoxBody>, hyper::Error> {
        let path = req.uri().path();
        let method = req.method();

        match (method, path) {
            (&Method::GET, "/health") => Ok(handler::health()),
            (&Method::POST, "/v1/chat/completions") => self.chat(req).await,
            _ => Ok(handler::not_found()),
        }
    }

    async fn chat(
        &self,
        req: Request<hyper::body::Incoming>,
    ) -> Result<Response<BoxBody>, hyper::Error> {
        // Collect body
        let body = req.collect().await?.to_bytes();

        // TODO: parse request, route to provider, return response
        let _ = body;

        // Log provider count for debugging
        tracing::debug!(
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
