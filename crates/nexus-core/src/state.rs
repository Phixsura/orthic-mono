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

    /// Get the number of strong references to this state.
    pub fn ref_count(&self) -> usize {
        Arc::strong_count(&self.inner)
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}
