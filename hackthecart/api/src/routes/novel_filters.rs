//! Novel HackTheCart-only filters: SNAP stretchers + price-per-protein.
//!
//! These endpoints use Postgres directly (not Typesense) because they require
//! per-request math joins against product_nutrition and price_observations.

use axum::{extract::{Query, State}, routing::get, Json, Router};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::error::ApiError;
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/products/snap-stretchers", get(snap_stretchers))
        .route("/products/protein-value", get(protein_value))
        .route("/products/below-average", get(below_average))
        .route("/products/walking-distance", get(walking_distance))
}

#[derive(Deserialize)]
pub struct NovelFilterQuery {
    pub zip: Option<String>,
    pub radius_mi: Option<f64>,
    pub limit: Option<i64>,
}

#[derive(Serialize)]
pub struct NovelProduct {
    pub id: i64,
    pub name: String,
    pub brand: Option<String>,
    pub image_url: Option<String>,
    pub price_cents: i64,
    pub store_name: String,
    pub store_id: i64,
    pub distance_mi: Option<f64>,
    pub metric_value: f64,
    pub metric_label: String,
}

type NovelRow = (
    i64,
    String,
    Option<String>,
    Option<String>,
    i64,
    String,
    i64,
    f64,
);

/// SNAP Stretcher: highest calories per dollar among SNAP-eligible products.
pub async fn snap_stretchers(
    State(state): State<Arc<AppState>>,
    Query(q): Query<NovelFilterQuery>,
) -> Result<Json<Vec<NovelProduct>>, ApiError> {
    let pool = state
        .pool
        .as_ref()
        .ok_or_else(|| ApiError::Internal(anyhow::anyhow!("no db")))?;
    let limit = q.limit.unwrap_or(50).min(200);

    let rows: Vec<NovelRow> = sqlx::query_as(
        r#"
        SELECT
            p.id,
            p.name,
            p.brand,
            p.image_url,
            MIN(cp.price_cents) as min_price,
            s.name as store_name,
            s.id as store_id,
            (pn.calories * 100.0 / (MIN(cp.price_cents)::float / 100.0)) as cal_per_dollar
        FROM canonical_products p
        JOIN product_nutrition pn ON pn.canonical_product_id = p.id
        JOIN store_listings sl ON sl.canonical_product_id = p.id AND sl.is_active
        JOIN confirmed_prices cp ON cp.canonical_product_id = p.id AND cp.store_id = sl.store_id
        JOIN stores s ON s.id = sl.store_id
        WHERE p.snap_eligible = TRUE
          AND pn.calories IS NOT NULL AND pn.calories > 0
          AND cp.price_cents > 0
          AND s.accepts_snap = TRUE
        GROUP BY p.id, p.name, p.brand, p.image_url, s.id, s.name, pn.calories
        ORDER BY cal_per_dollar DESC
        LIMIT $1
        "#,
    )
    .bind(limit)
    .fetch_all(pool)
    .await
    .map_err(|e| ApiError::Internal(e.into()))?;

    let results = rows
        .into_iter()
        .map(|(id, name, brand, image, price, store, store_id, cal_per_dollar)| NovelProduct {
            id,
            name,
            brand,
            image_url: image,
            price_cents: price,
            store_name: store,
            store_id,
            distance_mi: None,
            metric_value: cal_per_dollar.round(),
            metric_label: format!("{} cal/$", cal_per_dollar.round() as i64),
        })
        .collect();

    Ok(Json(results))
}

/// Price per gram of protein: fitness community gold.
pub async fn protein_value(
    State(state): State<Arc<AppState>>,
    Query(q): Query<NovelFilterQuery>,
) -> Result<Json<Vec<NovelProduct>>, ApiError> {
    let pool = state
        .pool
        .as_ref()
        .ok_or_else(|| ApiError::Internal(anyhow::anyhow!("no db")))?;
    let limit = q.limit.unwrap_or(50).min(200);

    let rows: Vec<NovelRow> = sqlx::query_as(
        r#"
        SELECT
            p.id,
            p.name,
            p.brand,
            p.image_url,
            MIN(cp.price_cents) as min_price,
            s.name as store_name,
            s.id as store_id,
            (MIN(cp.price_cents)::float / 100.0 / NULLIF(pn.protein_g, 0)) as dollars_per_g_protein
        FROM canonical_products p
        JOIN product_nutrition pn ON pn.canonical_product_id = p.id
        JOIN store_listings sl ON sl.canonical_product_id = p.id AND sl.is_active
        JOIN confirmed_prices cp ON cp.canonical_product_id = p.id AND cp.store_id = sl.store_id
        JOIN stores s ON s.id = sl.store_id
        WHERE pn.protein_g IS NOT NULL AND pn.protein_g >= 5
          AND cp.price_cents > 0
        GROUP BY p.id, p.name, p.brand, p.image_url, s.id, s.name, pn.protein_g
        ORDER BY dollars_per_g_protein ASC
        LIMIT $1
        "#,
    )
    .bind(limit)
    .fetch_all(pool)
    .await
    .map_err(|e| ApiError::Internal(e.into()))?;

    let results = rows
        .into_iter()
        .map(|(id, name, brand, image, price, store, store_id, dpg)| NovelProduct {
            id,
            name,
            brand,
            image_url: image,
            price_cents: price,
            store_name: store,
            store_id,
            distance_mi: None,
            metric_value: (dpg * 100.0).round() / 100.0,
            metric_label: format!("${:.2}/g protein", dpg),
        })
        .collect();

    Ok(Json(results))
}

/// Products currently priced below their 90-day average.
pub async fn below_average(
    State(state): State<Arc<AppState>>,
    Query(q): Query<NovelFilterQuery>,
) -> Result<Json<Vec<NovelProduct>>, ApiError> {
    let pool = state
        .pool
        .as_ref()
        .ok_or_else(|| ApiError::Internal(anyhow::anyhow!("no db")))?;
    let limit = q.limit.unwrap_or(50).min(200);

    let rows: Vec<NovelRow> = sqlx::query_as(
        r#"
        WITH current_prices AS (
            SELECT canonical_product_id, store_id, MIN(price_cents) as current_price
            FROM confirmed_prices
            GROUP BY canonical_product_id, store_id
        ),
        historical AS (
            SELECT sl.canonical_product_id, sl.store_id,
                   AVG(pod.avg_price_cents)::bigint as avg_90d
            FROM store_listings sl
            JOIN price_observations_daily pod ON pod.store_listing_id = sl.id
            WHERE pod.day > NOW() - INTERVAL '90 days'
            GROUP BY sl.canonical_product_id, sl.store_id
            HAVING COUNT(*) >= 10
        )
        SELECT
            p.id, p.name, p.brand, p.image_url,
            cp.current_price,
            s.name as store_name,
            s.id as store_id,
            ((h.avg_90d - cp.current_price)::float / h.avg_90d * 100) as pct_below_avg
        FROM canonical_products p
        JOIN current_prices cp ON cp.canonical_product_id = p.id
        JOIN historical h ON h.canonical_product_id = p.id AND h.store_id = cp.store_id
        JOIN stores s ON s.id = cp.store_id
        WHERE cp.current_price < h.avg_90d * 0.85
        ORDER BY pct_below_avg DESC
        LIMIT $1
        "#,
    )
    .bind(limit)
    .fetch_all(pool)
    .await
    .map_err(|e| ApiError::Internal(e.into()))?;

    let results = rows
        .into_iter()
        .map(|(id, name, brand, image, price, store, store_id, pct)| NovelProduct {
            id,
            name,
            brand,
            image_url: image,
            price_cents: price,
            store_name: store,
            store_id,
            distance_mi: None,
            metric_value: pct,
            metric_label: format!("{:.0}% below 90-day avg", pct),
        })
        .collect();

    Ok(Json(results))
}

/// Cheapest grocery items within 1 mile walking distance.
pub async fn walking_distance(
    State(state): State<Arc<AppState>>,
    Query(q): Query<NovelFilterQuery>,
) -> Result<Json<Vec<NovelProduct>>, ApiError> {
    let pool = state
        .pool
        .as_ref()
        .ok_or_else(|| ApiError::Internal(anyhow::anyhow!("no db")))?;
    let zip = q
        .zip
        .ok_or_else(|| ApiError::BadRequest("zip required".into()))?;
    let limit = q.limit.unwrap_or(50).min(200);

    let rows: Vec<NovelRow> = sqlx::query_as(
        r#"
        WITH origin AS (
            SELECT lat, lng FROM postal_codes WHERE zip = $1 LIMIT 1
        )
        SELECT
            p.id, p.name, p.brand, p.image_url,
            MIN(cp.price_cents) as min_price,
            s.name as store_name,
            s.id as store_id,
            (3959 * acos(
                cos(radians((SELECT lat FROM origin))) * cos(radians(s.lat)) *
                cos(radians(s.lng) - radians((SELECT lng FROM origin))) +
                sin(radians((SELECT lat FROM origin))) * sin(radians(s.lat))
            )) as distance_mi
        FROM canonical_products p
        JOIN store_listings sl ON sl.canonical_product_id = p.id AND sl.is_active
        JOIN confirmed_prices cp ON cp.canonical_product_id = p.id AND cp.store_id = sl.store_id
        JOIN stores s ON s.id = sl.store_id
        GROUP BY p.id, p.name, p.brand, p.image_url, s.id, s.name, s.lat, s.lng
        HAVING (3959 * acos(
            cos(radians((SELECT lat FROM origin))) * cos(radians(s.lat)) *
            cos(radians(s.lng) - radians((SELECT lng FROM origin))) +
            sin(radians((SELECT lat FROM origin))) * sin(radians(s.lat))
        )) <= 1.0
        ORDER BY min_price ASC
        LIMIT $2
        "#,
    )
    .bind(&zip)
    .bind(limit)
    .fetch_all(pool)
    .await
    .map_err(|e| ApiError::Internal(e.into()))?;

    let results = rows
        .into_iter()
        .map(|(id, name, brand, image, price, store, store_id, dist)| NovelProduct {
            id,
            name,
            brand,
            image_url: image,
            price_cents: price,
            store_name: store,
            store_id,
            distance_mi: Some(dist),
            metric_value: dist,
            metric_label: format!("{:.1} mi walk", dist),
        })
        .collect();

    Ok(Json(results))
}
