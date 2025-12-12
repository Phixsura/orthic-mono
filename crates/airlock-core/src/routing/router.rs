//! Request routing.

use std::collections::HashMap;

/// Route configuration.
#[derive(Debug, Clone)]
pub struct Route {
    pub pattern: String,
    pub provider: String,
    pub weight: u32,
}

/// Request router.
pub struct Router {
    routes: HashMap<String, Vec<Route>>,
    default_provider: Option<String>,
}

impl Router {
    pub fn new() -> Self {
        Self {
            routes: HashMap::new(),
            default_provider: None,
        }
    }

    pub fn add_route(&mut self, model: &str, route: Route) {
        self.routes
            .entry(model.to_string())
            .or_default()
            .push(route);
    }

    pub fn set_default(&mut self, provider: &str) {
        self.default_provider = Some(provider.to_string());
    }

    pub fn resolve(&self, model: &str) -> Option<&str> {
        // Exact match
        if let Some(routes) = self.routes.get(model) {
            if let Some(route) = routes.first() {
                return Some(&route.provider);
            }
        }

        // Prefix match
        for (pattern, routes) in &self.routes {
            if model.starts_with(pattern) {
                if let Some(route) = routes.first() {
                    return Some(&route.provider);
                }
            }
        }

        // Default
        self.default_provider.as_deref()
    }
}

impl Default for Router {
    fn default() -> Self {
        Self::new()
    }
}
