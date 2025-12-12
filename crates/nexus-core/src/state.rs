//! Application state.

use std::sync::Arc;

#[derive(Clone)]
pub struct AppState {
    inner: Arc<Inner>,
}

struct Inner {
    // TODO: add state fields
    // - agent registry
    // - workflow engine
    // - tool registry
}

impl AppState {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Inner {}),
        }
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}
