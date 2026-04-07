use crate::error::Result;
use crate::pool::Database;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct StoreRow {
    pub id: i64,
    pub chain: String,
    pub name: String,
    pub address: Option<String>,
    pub city: Option<String>,
    pub region: Option<String>,
    pub postal_code: Option<String>,
    pub country: Option<String>,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
}

pub struct StoreStore<'a> {
    db: &'a Database,
}

impl<'a> StoreStore<'a> {
    pub fn new(db: &'a Database) -> Self {
        Self { db }
    }

    pub async fn get_by_id(&self, id: i64) -> Result<Option<StoreRow>> {
        let row = sqlx::query_as::<_, StoreRow>(
            r#"SELECT id, chain, name, address, city, region, postal_code, country, lat, lon
               FROM stores WHERE id = $1"#,
        )
        .bind(id)
        .fetch_optional(&self.db.pool)
        .await?;
        Ok(row)
    }

    /// Find stores near a postal code within `radius_mi` miles.
    /// Uses haversine formula via lat/lon stored on stores table.
    pub async fn near(&self, zip: &str, radius_mi: f64) -> Result<Vec<StoreRow>> {
        // Resolve zip -> (lat, lon) via postal_codes lookup table
        let center: Option<(f64, f64)> = sqlx::query_as(
            r#"SELECT lat, lon FROM postal_codes WHERE postal_code = $1 LIMIT 1"#,
        )
        .bind(zip)
        .fetch_optional(&self.db.pool)
        .await?;

        let Some((lat, lon)) = center else {
            return Ok(vec![]);
        };

        // 1 mile ~ 1/69 degrees lat
        let rows = sqlx::query_as::<_, StoreRow>(
            r#"SELECT id, chain, name, address, city, region, postal_code, country, lat, lon
               FROM stores
               WHERE lat IS NOT NULL AND lon IS NOT NULL
                 AND 3959.0 * acos(
                       cos(radians($1)) * cos(radians(lat))
                       * cos(radians(lon) - radians($2))
                       + sin(radians($1)) * sin(radians(lat))
                     ) <= $3
               ORDER BY chain, name
               LIMIT 200"#,
        )
        .bind(lat)
        .bind(lon)
        .bind(radius_mi)
        .fetch_all(&self.db.pool)
        .await?;
        Ok(rows)
    }
}
