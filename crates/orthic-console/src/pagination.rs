//! Generic pagination types for API responses.

use serde::{Deserialize, Serialize};

/// Generic paginated response wrapper.
///
/// Provides consistent pagination across all list endpoints.
///
/// # Example
///
/// ```rust,ignore
/// use orthic_console::pagination::Paginated;
///
/// let result = Paginated::new(items, total, page, per_page);
/// ```
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Paginated<T> {
    /// List of items for current page.
    pub items: Vec<T>,
    /// Total number of items across all pages.
    pub total: i64,
    /// Current page number (1-based).
    pub page: i64,
    /// Number of items per page.
    pub per_page: i64,
    /// Total number of pages.
    pub total_pages: i64,
}

impl<T> Paginated<T> {
    /// Create a new paginated response.
    ///
    /// # Arguments
    /// * `items` - Items for the current page
    /// * `total` - Total count across all pages
    /// * `page` - Current page (1-based)
    /// * `per_page` - Items per page
    pub fn new(items: Vec<T>, total: i64, page: i64, per_page: i64) -> Self {
        let total_pages = if per_page > 0 {
            (total + per_page - 1) / per_page
        } else {
            0
        };
        Self {
            items,
            total,
            page,
            per_page,
            total_pages,
        }
    }

    /// Create from offset-based pagination.
    ///
    /// Converts offset/limit to page-based pagination for API responses.
    pub fn from_offset(items: Vec<T>, total: i64, offset: i64, limit: i64) -> Self {
        let page = if limit > 0 { offset / limit + 1 } else { 1 };
        Self::new(items, total, page, limit)
    }

    /// Check if there are more pages.
    pub fn has_next(&self) -> bool {
        self.page < self.total_pages
    }

    /// Check if there are previous pages.
    pub fn has_prev(&self) -> bool {
        self.page > 1
    }

    /// Get next page number, if any.
    pub fn next_page(&self) -> Option<i64> {
        if self.has_next() {
            Some(self.page + 1)
        } else {
            None
        }
    }

    /// Map items to a different type.
    pub fn map<U, F>(self, f: F) -> Paginated<U>
    where
        F: FnMut(T) -> U,
    {
        Paginated {
            items: self.items.into_iter().map(f).collect(),
            total: self.total,
            page: self.page,
            per_page: self.per_page,
            total_pages: self.total_pages,
        }
    }
}

impl<T> Default for Paginated<T> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            total: 0,
            page: 1,
            per_page: 20,
            total_pages: 0,
        }
    }
}

/// Query parameters for pagination.
///
/// Used in list endpoints to specify page and size.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PaginationQuery {
    /// Page number (1-based). Defaults to 1.
    pub page: Option<i64>,
    /// Items per page. Defaults to 20, max 100.
    pub per_page: Option<i64>,
}

impl PaginationQuery {
    /// Default items per page.
    pub const DEFAULT_PER_PAGE: i64 = 20;
    /// Maximum items per page.
    pub const MAX_PER_PAGE: i64 = 100;

    /// Get page number with default.
    pub fn page(&self) -> i64 {
        self.page.unwrap_or(1).max(1)
    }

    /// Get items per page with default and max limit.
    pub fn per_page(&self) -> i64 {
        self.per_page
            .unwrap_or(Self::DEFAULT_PER_PAGE)
            .clamp(1, Self::MAX_PER_PAGE)
    }

    /// Calculate SQL offset from page and per_page.
    pub fn offset(&self) -> i64 {
        (self.page() - 1) * self.per_page()
    }

    /// Calculate SQL limit.
    pub fn limit(&self) -> i64 {
        self.per_page()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_paginated_new() {
        let items = vec![1, 2, 3];
        let result = Paginated::new(items, 10, 1, 3);

        assert_eq!(result.items.len(), 3);
        assert_eq!(result.total, 10);
        assert_eq!(result.page, 1);
        assert_eq!(result.per_page, 3);
        assert_eq!(result.total_pages, 4); // ceil(10/3)
    }

    #[test]
    fn test_paginated_from_offset() {
        let items = vec!["a", "b"];
        let result = Paginated::from_offset(items, 100, 20, 10);

        assert_eq!(result.page, 3); // offset 20, limit 10 = page 3
        assert_eq!(result.total_pages, 10);
    }

    #[test]
    fn test_paginated_has_next() {
        let p1 = Paginated::<()>::new(vec![], 100, 1, 10);
        assert!(p1.has_next());

        let p2 = Paginated::<()>::new(vec![], 100, 10, 10);
        assert!(!p2.has_next());
    }

    #[test]
    fn test_paginated_map() {
        let nums = Paginated::new(vec![1, 2, 3], 3, 1, 10);
        let strings = nums.map(|n| n.to_string());

        assert_eq!(strings.items, vec!["1", "2", "3"]);
        assert_eq!(strings.total, 3);
    }

    #[test]
    fn test_pagination_query_defaults() {
        let q = PaginationQuery::default();
        assert_eq!(q.page(), 1);
        assert_eq!(q.per_page(), 20);
        assert_eq!(q.offset(), 0);
    }

    #[test]
    fn test_pagination_query_limits() {
        let q = PaginationQuery {
            page: Some(2),
            per_page: Some(500), // Over max
        };
        assert_eq!(q.per_page(), 100); // Clamped to max
        assert_eq!(q.offset(), 100); // (2-1) * 100
    }
}
