//! PII rule storage operations.

use crate::{DbPool, PiiRule, PiiRuleChangeset, StorageError};
use chrono::{DateTime, Utc};

/// PII rule store.
#[derive(Clone)]
pub struct PiiRuleStore {
    pool: DbPool,
}

impl PiiRuleStore {
    /// Create a new PII rule store.
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }

    /// Get all enabled rules, ordered by priority.
    pub async fn list_enabled(&self) -> Result<Vec<PiiRule>, StorageError> {
        sqlx::query_as::<_, PiiRule>(
            r#"
            SELECT * FROM pii_rules
            WHERE is_enabled = TRUE
            ORDER BY priority ASC, id ASC
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(StorageError::from)
    }

    /// Get all rules (including disabled).
    pub async fn list_all(&self) -> Result<Vec<PiiRule>, StorageError> {
        sqlx::query_as::<_, PiiRule>(
            r#"
            SELECT * FROM pii_rules
            ORDER BY priority ASC, id ASC
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(StorageError::from)
    }

    /// Get rules by category.
    pub async fn list_by_category(&self, category: &str) -> Result<Vec<PiiRule>, StorageError> {
        sqlx::query_as::<_, PiiRule>(
            r#"
            SELECT * FROM pii_rules
            WHERE category = $1 AND is_enabled = TRUE
            ORDER BY priority ASC
            "#,
        )
        .bind(category)
        .fetch_all(&self.pool)
        .await
        .map_err(StorageError::from)
    }

    /// Get a rule by ID.
    pub async fn get(&self, id: i32) -> Result<PiiRule, StorageError> {
        sqlx::query_as::<_, PiiRule>("SELECT * FROM pii_rules WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or_else(|| StorageError::NotFound(format!("pii_rule:{}", id)))
    }

    /// Get a rule by name.
    pub async fn get_by_name(&self, name: &str) -> Result<PiiRule, StorageError> {
        sqlx::query_as::<_, PiiRule>("SELECT * FROM pii_rules WHERE name = $1")
            .bind(name)
            .fetch_optional(&self.pool)
            .await?
            .ok_or_else(|| StorageError::NotFound(format!("pii_rule:{}", name)))
    }

    /// Create a custom rule.
    ///
    /// Returns the new rule ID.
    pub async fn create(&self, changeset: PiiRuleChangeset) -> Result<i32, StorageError> {
        let name = changeset
            .name
            .ok_or_else(|| StorageError::Invalid("name is required".into()))?;
        let display_name = changeset
            .display_name
            .ok_or_else(|| StorageError::Invalid("display_name is required".into()))?;
        let pattern = changeset
            .pattern
            .ok_or_else(|| StorageError::Invalid("pattern is required".into()))?;
        let category = changeset
            .category
            .ok_or_else(|| StorageError::Invalid("category is required".into()))?;

        let id = sqlx::query_scalar::<_, i32>(
            r#"
            INSERT INTO pii_rules (
                name, display_name, description, pattern, validator_name,
                confidence, mask_mode, mask_pattern, category, risk_level,
                is_builtin, is_enabled, priority
            ) VALUES (
                $1, $2, $3, $4, $5,
                $6, $7, $8, $9, $10,
                FALSE, $11, $12
            )
            RETURNING id
            "#,
        )
        .bind(&name)
        .bind(&display_name)
        .bind(changeset.description.flatten())
        .bind(&pattern)
        .bind(changeset.validator_name.flatten())
        .bind(changeset.confidence.as_deref().unwrap_or("0.95"))
        .bind(changeset.mask_mode.as_deref().unwrap_or("partial"))
        .bind(changeset.mask_pattern.flatten())
        .bind(&category)
        .bind(changeset.risk_level.as_deref().unwrap_or("medium"))
        .bind(changeset.is_enabled.unwrap_or(true))
        .bind(changeset.priority.unwrap_or(100))
        .fetch_one(&self.pool)
        .await?;

        Ok(id)
    }

    /// Update a rule.
    ///
    /// Builtin rules can only have is_enabled updated.
    pub async fn update(&self, id: i32, changeset: PiiRuleChangeset) -> Result<(), StorageError> {
        let rule = self.get(id).await?;

        if rule.is_builtin {
            // Builtin rules: only allow enabling/disabling
            if let Some(is_enabled) = changeset.is_enabled {
                sqlx::query(
                    "UPDATE pii_rules SET is_enabled = $1, updated_at = NOW() WHERE id = $2",
                )
                .bind(is_enabled)
                .bind(id)
                .execute(&self.pool)
                .await?;
            }
        } else {
            // Custom rules: update all fields
            sqlx::query(
                r#"
                UPDATE pii_rules SET
                    name = COALESCE($1, name),
                    display_name = COALESCE($2, display_name),
                    description = COALESCE($3, description),
                    pattern = COALESCE($4, pattern),
                    validator_name = COALESCE($5, validator_name),
                    confidence = COALESCE($6, confidence),
                    mask_mode = COALESCE($7, mask_mode),
                    mask_pattern = COALESCE($8, mask_pattern),
                    category = COALESCE($9, category),
                    risk_level = COALESCE($10, risk_level),
                    is_enabled = COALESCE($11, is_enabled),
                    priority = COALESCE($12, priority),
                    updated_at = NOW()
                WHERE id = $13
                "#,
            )
            .bind(&changeset.name)
            .bind(&changeset.display_name)
            .bind(changeset.description.flatten())
            .bind(&changeset.pattern)
            .bind(changeset.validator_name.flatten())
            .bind(changeset.confidence)
            .bind(&changeset.mask_mode)
            .bind(changeset.mask_pattern.flatten())
            .bind(&changeset.category)
            .bind(&changeset.risk_level)
            .bind(changeset.is_enabled)
            .bind(changeset.priority)
            .bind(id)
            .execute(&self.pool)
            .await?;
        }

        Ok(())
    }

    /// Delete a rule.
    ///
    /// Builtin rules cannot be deleted.
    pub async fn delete(&self, id: i32) -> Result<(), StorageError> {
        let rule = self.get(id).await?;

        if rule.is_builtin {
            return Err(StorageError::InvalidOperation(
                "cannot delete builtin PII rule".into(),
            ));
        }

        sqlx::query("DELETE FROM pii_rules WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;

        Ok(())
    }

    /// Get the latest updated_at timestamp.
    ///
    /// Used for polling-based cache invalidation.
    pub async fn get_latest_updated_at(&self) -> Result<DateTime<Utc>, StorageError> {
        let ts: DateTime<Utc> =
            sqlx::query_scalar("SELECT COALESCE(MAX(updated_at), NOW()) FROM pii_rules")
                .fetch_one(&self.pool)
                .await?;
        Ok(ts)
    }

    /// Count rules by category.
    pub async fn count_by_category(&self) -> Result<Vec<(String, i64)>, StorageError> {
        let rows: Vec<(String, i64)> = sqlx::query_as(
            r#"
            SELECT category, COUNT(*) as count
            FROM pii_rules
            WHERE is_enabled = TRUE
            GROUP BY category
            ORDER BY category
            "#,
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_changeset_builder() {
        let changeset = PiiRuleChangeset::new()
            .name("test_rule")
            .display_name("Test Rule")
            .pattern(r"\d+")
            .category("test")
            .confidence("0.95")
            .mask_mode("partial")
            .priority(50);

        assert_eq!(changeset.name, Some("test_rule".to_string()));
        assert_eq!(changeset.display_name, Some("Test Rule".to_string()));
        assert_eq!(changeset.pattern, Some(r"\d+".to_string()));
        assert_eq!(changeset.category, Some("test".to_string()));
        assert_eq!(changeset.confidence, Some("0.95".to_string()));
        assert_eq!(changeset.mask_mode, Some("partial".to_string()));
        assert_eq!(changeset.priority, Some(50));
    }

    #[test]
    fn test_changeset_optional_fields() {
        let changeset = PiiRuleChangeset::new()
            .name("rule")
            .display_name("Rule")
            .pattern(r".*")
            .category("test")
            .description(Some("A description".to_string()))
            .validator_name(Some("luhn".to_string()))
            .mask_pattern(Some("{first4}****".to_string()));

        assert_eq!(
            changeset.description,
            Some(Some("A description".to_string()))
        );
        assert_eq!(changeset.validator_name, Some(Some("luhn".to_string())));
        assert_eq!(
            changeset.mask_pattern,
            Some(Some("{first4}****".to_string()))
        );
    }

    #[test]
    fn test_changeset_defaults() {
        let changeset = PiiRuleChangeset::new();

        assert!(changeset.name.is_none());
        assert!(changeset.confidence.is_none());
        assert!(changeset.is_enabled.is_none());
        assert!(changeset.priority.is_none());
    }
}
