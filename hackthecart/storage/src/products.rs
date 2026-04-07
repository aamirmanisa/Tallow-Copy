use crate::error::Result;
use crate::pool::Database;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct ProductRow {
    pub id: i64,
    pub upc: Option<String>,
    pub name: String,
    pub brand: Option<String>,
    pub category: Option<String>,
    pub size_value: Option<f64>,
    pub size_unit: Option<String>,
    pub image_url: Option<String>,
}

pub struct ProductStore<'a> {
    db: &'a Database,
}

impl<'a> ProductStore<'a> {
    pub fn new(db: &'a Database) -> Self {
        Self { db }
    }

    pub async fn get_by_id(&self, id: i64) -> Result<Option<ProductRow>> {
        let row = sqlx::query_as::<_, ProductRow>(
            r#"SELECT id, upc, name, brand, category, size_value, size_unit, image_url
               FROM canonical_products WHERE id = $1"#,
        )
        .bind(id)
        .fetch_optional(&self.db.pool)
        .await?;
        Ok(row)
    }

    pub async fn search(&self, query: &str, limit: i64) -> Result<Vec<ProductRow>> {
        let pattern = format!("%{}%", query);
        let rows = sqlx::query_as::<_, ProductRow>(
            r#"SELECT id, upc, name, brand, category, size_value, size_unit, image_url
               FROM canonical_products
               WHERE name ILIKE $1 OR brand ILIKE $1
               ORDER BY name
               LIMIT $2"#,
        )
        .bind(&pattern)
        .bind(limit)
        .fetch_all(&self.db.pool)
        .await?;
        Ok(rows)
    }

    pub async fn get_by_ids(&self, ids: &[i64]) -> Result<Vec<ProductRow>> {
        if ids.is_empty() {
            return Ok(vec![]);
        }
        let rows = sqlx::query_as::<_, ProductRow>(
            r#"SELECT id, upc, name, brand, category, size_value, size_unit, image_url
               FROM canonical_products WHERE id = ANY($1)"#,
        )
        .bind(ids)
        .fetch_all(&self.db.pool)
        .await?;
        Ok(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore]
    async fn test_get_by_id() {
        // Requires live DB. Run with: RUN_DB_TESTS=1 cargo test -- --ignored
    }

    #[test]
    fn test_product_row_serialization() {
        let row = ProductRow {
            id: 1,
            upc: Some("012345678901".into()),
            name: "Test Product".into(),
            brand: None,
            category: None,
            size_value: None,
            size_unit: None,
            image_url: None,
        };
        let json = serde_json::to_string(&row).unwrap();
        assert!(json.contains("Test Product"));
    }
}
