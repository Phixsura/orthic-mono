//! Request handlers.

use bytes::Bytes;
use http::{Response, StatusCode};
use http_body_util::{combinators::BoxBody as HttpBoxBody, BodyExt, Empty, Full, StreamBody};
use hyper::body::Frame;
use std::convert::Infallible;

pub type BoxBody = HttpBoxBody<Bytes, Infallible>;

pub fn full(data: impl Into<Bytes>) -> BoxBody {
    Full::new(data.into()).map_err(|_| unreachable!()).boxed()
}

pub fn empty() -> BoxBody {
    Empty::new().map_err(|_| unreachable!()).boxed()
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
        .unwrap()
}

pub fn not_found() -> Response<BoxBody> {
    Response::builder()
        .status(StatusCode::NOT_FOUND)
        .body(full("not found"))
        .unwrap()
}

pub fn error(status: StatusCode, msg: &str) -> Response<BoxBody> {
    Response::builder()
        .status(status)
        .header("content-type", "application/json")
        .body(full(format!(r#"{{"error":"{}"}}"#, msg)))
        .unwrap()
}
