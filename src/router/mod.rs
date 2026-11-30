//! Path-based router mapping URLs to view names.

use crate::config::RouteConfig;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct Router {
    // Exact path → view name
    exact: HashMap<String, String>,
    // Preserve insertion order for future pattern matching
    routes: Vec<RouteConfig>,
}

impl Router {
    pub fn new(routes: Vec<RouteConfig>) -> Self {
        let mut exact = HashMap::with_capacity(routes.len());
        for route in &routes {
            exact.insert(route.path.clone(), route.view.clone());
        }
        Self { exact, routes }
    }

    pub fn from_configs(routes: &[RouteConfig]) -> Self {
        Self::new(routes.to_vec())
    }

    /// Resolve a request path to a view name.
    ///
    /// Trailing-slash normalization: `/about/` matches `/about` if registered.
    pub fn resolve(&self, path: &str) -> Option<&str> {
        if let Some(view) = self.exact.get(path) {
            return Some(view.as_str());
        }
        if path.len() > 1 && path.ends_with('/') {
            let trimmed = &path[..path.len() - 1];
            if let Some(view) = self.exact.get(trimmed) {
                return Some(view.as_str());
            }
        } else if !path.ends_with('/') {
            let with_slash = format!("{}/", path);
            if let Some(view) = self.exact.get(&with_slash) {
                return Some(view.as_str());
            }
        }
        None
    }

    pub fn routes(&self) -> &[RouteConfig] {
        &self.routes
    }

    pub fn len(&self) -> usize {
        self.routes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.routes.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Router {
        Router::new(vec![
            RouteConfig {
                path: "/".into(),
                view: "home".into(),
            },
            RouteConfig {
                path: "/about".into(),
                view: "about".into(),
            },
        ])
    }

    #[test]
    fn resolve_exact() {
        let r = sample();
        assert_eq!(r.resolve("/"), Some("home"));
        assert_eq!(r.resolve("/about"), Some("about"));
        assert_eq!(r.resolve("/missing"), None);
    }

    #[test]
    fn trailing_slash_normalization() {
        let r = sample();
        assert_eq!(r.resolve("/about/"), Some("about"));
    }

    #[test]
    fn root_not_stripped() {
        let r = sample();
        assert_eq!(r.resolve("/"), Some("home"));
    }
}
