//! Proxy core - request/response handling.

mod pipeline;
mod request;
mod response;

pub use pipeline::{BoxFuture, Pipeline, Stage};
pub use request::ProxyRequest;
pub use response::ProxyResponse;
