use crate::error::Result;
use crate::pool::Database;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct PriceRow {
    pub id: i64,
    pub product_id: i64,
    pub store_id: i64,
    pub price_cents: i64,
    pub currency: String,
    pub on_sale: bool,
    pub observed_at: DateTime<Utc>,
}

pub struct PriceStore<'a> {
    db: &'a Database,
}

impl<'a> PriceStore<'a> {
    pub fn new(db: &'a Database) -> Self {
        Self { db }
    }

    pub async fn latest_for_product(&self, product_id: i64) -> Result<Vec<PriceRow>> {
        let rows = sqlx::query_as::<_, PriceRow>(
            r#"SELECT DISTINCT ON (store_id)
                  id, product_id, store_id, price_cents, currency, on_sale, observed_at
               FROM price_observations
               WHERE product_id = $1
               ORDER BY store_id, observed_at DESC"#,
        )
        .bind(product_id)
        .fetch_all(&self.db.pool)
        .await?;
        Ok(rows)
    }

    pub async fn history(
        &self,
        product_id: i64,
        store_id: i64,
        limit: i64,
    ) -> Result<Vec<PriceRow>> {
        let rows = sqlx::query_as::<_, PriceRow>(
            r#"SELECT id, product_id, store_id, price_cents, currency, on_sale, observed_at
               FROM price_observations
               WHERE product_id = $1 AND store_id = $2
               ORDER BY observed_at DESC
               LIMIT $3"#,
        )
        .bind(product_id)
        .bind(store_id)
        .bind(limit)
        .fetch_all(&self.db.pool)
        .await?;
        Ok(rows)
    }

    pub async fn insert(
        &self,
        product_id: i64,
        store_id: i64,
        price_cents: i64,
        currency: &str,
        on_sale: bool,
    ) -> Result<i64> {
        let row: (i64,) = sqlx::query_as(
            r#"INSERT INTO price_observations
                  (product_id, store_id, price_cents, currency, on_sale, observed_at)
               VALUES ($1, $2, $3, $4, $5, NOW())
               RETURNING id"#,
        )
        .bind(product_id)
        .bind(store_id)
        .bind(price_cents)
        .bind(currency)
        .bind(on_sale)
        .fetch_one(&self.db.pool)
        .await?;
        Ok(row.0)
    }
}
