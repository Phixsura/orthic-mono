//! Request handlers.

use bytes::Bytes;
use http::{Response, StatusCode};
use http_body_util::{combinators::BoxBody as HttpBoxBody, BodyExt, Empty, Full, StreamBody};
use hyper::body::Frame;
use serde::Serialize;
use std::convert::Infallible;

pub type BoxBody = HttpBoxBody<Bytes, Infallible>;

/// Create a full body from data.
///
/// # Safety
/// The `unreachable!()` is safe because `Full<Bytes>` has error type `Infallible`,
/// which is an enum with no variants and cannot be constructed.
pub fn full(data: impl Into<Bytes>) -> BoxBody {
    Full::new(data.into())
        .map_err(|infallible: Infallible| match infallible {})
        .boxed()
}

/// Create an empty body.
///
/// # Safety
/// The `unreachable!()` is safe because `Empty<Bytes>` has error type `Infallible`,
/// which is an enum with no variants and cannot be constructed.
pub fn empty() -> BoxBody {
    Empty::new()
        .map_err(|infallible: Infallible| match infallible {})
        .boxed()
}

pub fn stream<S>(stream: S) -> BoxBody
where
    S: futures::Stream<Item = Result<Frame<Bytes>, Infallible>> + Send + Sync + 'static,
{
    StreamBody::new(stream).boxed()
}

pub fn health() -> Response<BoxBody> {
    Response::builder()
        .status(StatusCode::OK)
        .header("content-type", "application/json")
        .body(full(r#"{"status":"ok"}"#))
        .expect("static health response is valid")
}

pub fn not_found() -> Response<BoxBody> {
    Response::builder()
        .status(StatusCode::NOT_FOUND)
        .body(full("not found"))
        .expect("static not_found response is valid")
}

/// Error response structure.
#[derive(Serialize)]
struct ErrorResponse<'a> {
    error: &'a str,
}

/// CORS preflight response for OPTIONS requests.
/// Returns 204 No Content with permissive CORS headers so browser clients
/// can make cross-origin API calls.
pub fn cors_preflight() -> Response<BoxBody> {
    Response::builder()
        .status(StatusCode::NO_CONTENT)
        .header("Access-Control-Allow-Origin", "*")
        .header(
            "Access-Control-Allow-Methods",
            "GET, POST, PUT, DELETE, OPTIONS",
        )
        .header(
            "Access-Control-Allow-Headers",
            "Authorization, Content-Type, X-Orthic-Version, X-Orthic-Session-Id, \
             X-Orthic-Signature, X-Orthic-Nonce, X-Orthic-Timestamp",
        )
        .header("Access-Control-Max-Age", "86400")
        .body(empty())
        .expect("static cors_preflight response is valid")
}

pub fn error(status: StatusCode, msg: &str) -> Response<BoxBody> {
    // Use serde_json to properly escape the message and prevent JSON injection
    let body = serde_json::to_string(&ErrorResponse { error: msg })
        .unwrap_or_else(|_| r#"{"error":"internal error"}"#.to_string());
    Response::builder()
        .status(status)
        .header("content-type", "application/json")
        .body(full(body))
        .expect("valid response")
}
