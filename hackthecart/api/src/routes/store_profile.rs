//! GET /api/v1/stores — list all tracked Houston stores
//! GET /api/v1/stores/:chain — single store profile + products
//! GET /api/v1/stores/:chain/:zip — store profile scoped to a ZIP
//!
//! Powers the /stores listing page and /store/[chain] profile page.
//! Each store profile returns: store info, product count, top deals,
//! category breakdown, price stats, and a paginated product list
//! scoped to that single store.

use std::sync::Arc;

use crate::error::ApiError;
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::Json;
use serde::{Deserialize, Serialize};

// ---------- List all stores ----------

#[derive(Debug, Serialize)]
pub struct StoreListResponse {
    pub stores: Vec<StoreSummary>,
    pub total: usize,
}

#[derive(Debug, Serialize)]
pub struct StoreSummary {
    pub store_id: String,
    pub name: String,
    pub logo_url: Option<String>,
    pub location_count: i64,
    pub product_count: i64,
    pub avg_basket_cents: Option<i64>,
    pub price_index: Option<f64>,
    pub categories: Vec<String>,
    pub has_snap: bool,
    pub has_delivery: bool,
    pub delivery_platforms: Vec<String>,
}

pub async fn list_stores(
    State(state): State<Arc<AppState>>,
) -> Result<Json<StoreListResponse>, ApiError> {
    // Query real store stats from price_observation + canonical_product.
    // Falls back to static list when DB is unavailable.
    let stores = if let Some(pool) = state.pool.as_ref() {
        let rows: Vec<(String, i64, i64, i64)> = sqlx::query_as(
            "SELECT store_id, \
                    COUNT(DISTINCT canonical_id) AS product_count, \
                    COUNT(*) FILTER (WHERE on_sale) AS on_sale_count, \
                    COALESCE(AVG(price_cents), 0)::BIGINT AS avg_price \
             FROM price_observation \
             WHERE observed_at >= NOW() - INTERVAL '7 days' \
             GROUP BY store_id \
             ORDER BY product_count DESC",
        )
        .fetch_all(pool)
        .await
        .unwrap_or_default();

        if rows.is_empty() {
            // DB is connected but no data yet — return static list
            static_store_list()
        } else {
            rows.iter()
                .filter_map(|(store_id, product_count, _on_sale, _avg)| {
                    let meta = STORE_METADATA.iter().find(|m| m.0 == store_id)?;
                    Some(StoreSummary {
                        store_id: store_id.clone(),
                        name: meta.1.to_string(),
                        logo_url: store_logo(store_id),
                        location_count: meta.2,
                        product_count: *product_count,
                        avg_basket_cents: None,
                        price_index: None,
                        categories: vec![],
                        has_snap: meta.3,
                        has_delivery: !meta.4.is_empty(),
                        delivery_platforms: meta.4.iter().map(|s| s.to_string()).collect(),
                    })
                })
                .collect()
        }
    } else {
        static_store_list()
    };
    let total = stores.len();
    Ok(Json(StoreListResponse { stores, total }))
}

/// Static store metadata: (id, name, location_count, has_snap, delivery_platforms)
const STORE_METADATA: &[(&str, &str, i64, bool, &[&str])] = &[
    ("heb", "H-E-B", 90, true, &["Favor", "Shipt"]),
    ("kroger", "Kroger", 100, true, &["Instacart", "Shipt"]),
    ("walmart", "Walmart", 80, true, &["Walmart+"]),
    ("target", "Target", 30, true, &["Shipt"]),
    ("aldi", "Aldi", 30, true, &["Instacart"]),
    ("sams", "Sam's Club", 10, true, &["Instacart"]),
    ("costco", "Costco", 10, true, &["Instacart"]),
    ("wholefoods", "Whole Foods", 10, true, &["Amazon Fresh"]),
    ("sprouts", "Sprouts", 10, true, &["Instacart"]),
    ("traderjoes", "Trader Joe's", 5, false, &[]),
    ("fiesta", "Fiesta Mart", 40, true, &["Instacart"]),
    ("hmart", "H Mart", 3, false, &[]),
    ("centralmarket", "Central Market", 2, true, &["Shipt"]),
];

fn static_store_list() -> Vec<StoreSummary> {
    STORE_METADATA.iter().map(|m| store_stub(m.0, m.1, m.2, m.3, m.4.iter().map(|s| *s).collect())).collect()
}

fn store_logo(id: &str) -> Option<String> {
    match id {
        "heb" => Some("https://upload.wikimedia.org/wikipedia/commons/thumb/6/6a/H-E-B_logo.svg/200px-H-E-B_logo.svg.png".into()),
        "kroger" => Some("https://upload.wikimedia.org/wikipedia/commons/thumb/6/69/Kroger_logo_%281961-2019%29.svg/200px-Kroger_logo_%281961-2019%29.svg.png".into()),
        "walmart" => Some("https://upload.wikimedia.org/wikipedia/commons/thumb/c/ca/Walmart_logo.svg/200px-Walmart_logo.svg.png".into()),
        "target" => Some("https://upload.wikimedia.org/wikipedia/commons/thumb/9/9a/Target_logo.svg/200px-Target_logo.svg.png".into()),
        "aldi" => Some("https://upload.wikimedia.org/wikipedia/commons/thumb/2/2f/ALDI_2024.svg/200px-ALDI_2024.svg.png".into()),
        "costco" => Some("https://upload.wikimedia.org/wikipedia/commons/thumb/5/59/Costco_Wholesale_logo_2010-10-26.svg/200px-Costco_Wholesale_logo_2010-10-26.svg.png".into()),
        "wholefoods" => Some("https://upload.wikimedia.org/wikipedia/commons/thumb/a/a2/Whole_Foods_Market_201x_logo.svg/200px-Whole_Foods_Market_201x_logo.svg.png".into()),
        "traderjoes" => Some("https://upload.wikimedia.org/wikipedia/en/thumb/c/c7/Trader_Joe%27s_logo.svg/200px-Trader_Joe%27s_logo.svg.png".into()),
        "sams" => Some("https://upload.wikimedia.org/wikipedia/commons/thumb/a/ae/Sam%27s_Club.svg/200px-Sam%27s_Club.svg.png".into()),
        "sprouts" => Some("https://upload.wikimedia.org/wikipedia/en/thumb/d/d6/Sprouts_Farmers_Market_logo.svg/200px-Sprouts_Farmers_Market_logo.svg.png".into()),
        "fiesta" => Some("https://upload.wikimedia.org/wikipedia/en/thumb/3/3d/Fiesta_Mart_logo.svg/200px-Fiesta_Mart_logo.svg.png".into()),
        "hmart" => Some("https://upload.wikimedia.org/wikipedia/en/thumb/7/74/H_Mart_logo.svg/200px-H_Mart_logo.svg.png".into()),
        "centralmarket" => Some("https://upload.wikimedia.org/wikipedia/en/thumb/0/09/Central_Market_logo.svg/200px-Central_Market_logo.svg.png".into()),
        _ => None,
    }
}

fn store_stub(id: &str, name: &str, locs: i64, snap: bool, delivery: Vec<&str>) -> StoreSummary {
    StoreSummary {
        store_id: id.to_string(),
        name: name.to_string(),
        logo_url: store_logo(id),
        location_count: locs,
        product_count: 0,
        avg_basket_cents: None,
        price_index: None,
        categories: vec![],
        has_snap: snap,
        has_delivery: !delivery.is_empty(),
        delivery_platforms: delivery.into_iter().map(String::from).collect(),
    }
}

// ---------- Single store profile ----------

#[derive(Debug, Deserialize)]
pub struct StoreProductsQuery {
    pub q: Option<String>,
    pub category: Option<String>,
    pub sort: Option<String>,
    pub on_sale: Option<bool>,
    pub snap_only: Option<bool>,
    #[serde(default = "default_limit")]
    pub limit: usize,
    #[serde(default)]
    pub offset: usize,
}

fn default_limit() -> usize {
    24
}

#[derive(Debug, Serialize)]
pub struct StoreProfileResponse {
    pub store: StoreSummary,
    pub zip: Option<String>,
    pub stats: StoreStats,
    pub top_deals: Vec<StoreProduct>,
    pub categories: Vec<CategoryCount>,
    pub products: Vec<StoreProduct>,
    pub total_products: usize,
}

#[derive(Debug, Serialize)]
pub struct StoreStats {
    pub total_products: i64,
    pub on_sale_count: i64,
    pub snap_eligible_count: i64,
    pub snap_restricted_tx_count: i64,
    pub avg_price_cents: i64,
    pub median_price_cents: i64,
    pub price_index: f64,
    pub last_crawled_at: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct CategoryCount {
    pub category: String,
    pub count: i64,
}

#[derive(Debug, Serialize)]
pub struct StoreProduct {
    pub canonical_id: String,
    pub name: String,
    pub brand: Option<String>,
    pub size: Option<String>,
    pub price_cents: i64,
    pub was_price_cents: Option<i64>,
    pub price_per_unit_cents: Option<i64>,
    pub unit_label: Option<String>,
    pub on_sale: bool,
    pub snap_eligible: bool,
    pub snap_restricted_tx: bool,
    pub image_url: Option<String>,
    pub category: Option<String>,
    pub equivalence_group_id: Option<String>,
}

pub async fn store_profile(
    State(state): State<Arc<AppState>>,
    Path(chain): Path<String>,
    Query(params): Query<StoreProductsQuery>,
) -> Result<Json<StoreProfileResponse>, ApiError> {
    // Validate chain exists in metadata
    let meta = STORE_METADATA
        .iter()
        .find(|m| m.0 == chain.as_str())
        .ok_or_else(|| ApiError::NotFound(format!("store '{}' not found", chain)))?;

    let store = store_stub(meta.0, meta.1, meta.2, meta.3, meta.4.iter().copied().collect());

    // Try to load real data from Postgres
    if let Some(pool) = state.pool.as_ref() {
        let limit = params.limit.min(100) as i64;
        let offset = params.offset as i64;

        // Stats for this store
        let stats_row: Option<(i64, i64, i64, i64, Option<String>)> = sqlx::query_as(
            "SELECT COUNT(DISTINCT po.canonical_id) AS total, \
                    COUNT(DISTINCT po.canonical_id) FILTER (WHERE po.on_sale) AS on_sale, \
                    COALESCE(AVG(po.price_cents), 0)::BIGINT AS avg_price, \
                    COALESCE(PERCENTILE_CONT(0.5) WITHIN GROUP (ORDER BY po.price_cents), 0)::BIGINT AS median_price, \
                    MAX(po.observed_at)::text AS last_crawled \
             FROM price_observation po \
             WHERE po.store_id = $1 \
               AND po.observed_at >= NOW() - INTERVAL '7 days'",
        )
        .bind(&chain)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten();

        let (total_products, on_sale_count, avg_price_cents, median_price_cents, last_crawled_at) =
            stats_row.unwrap_or((0, 0, 0, 0, None));

        // SNAP eligible count
        let snap_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(DISTINCT po.canonical_id) \
             FROM price_observation po \
             JOIN snap_eligibility se ON se.canonical_product_id::text = po.canonical_id \
             WHERE po.store_id = $1 AND se.snap_eligible = true \
               AND po.observed_at >= NOW() - INTERVAL '7 days'",
        )
        .bind(&chain)
        .fetch_one(pool)
        .await
        .unwrap_or(0);

        // Products at this store
        let product_rows: Vec<(String, String, Option<String>, Option<String>, i64, Option<i64>, bool, Option<bool>, Option<String>, Option<String>)> = sqlx::query_as(
            "SELECT cp.id::text, cp.name, cp.brand, cp.size_value::text, \
                    po.price_cents::BIGINT, \
                    (LAG(po.price_cents) OVER (PARTITION BY po.canonical_id ORDER BY po.observed_at))::BIGINT AS was_price, \
                    po.on_sale, \
                    se.snap_eligible, \
                    cp.image_url, \
                    cp.category \
             FROM price_observation po \
             JOIN canonical_products cp ON cp.id::text = po.canonical_id \
             LEFT JOIN snap_eligibility se ON se.canonical_product_id = cp.id \
             WHERE po.store_id = $1 \
               AND po.observed_at >= NOW() - INTERVAL '7 days' \
             ORDER BY po.price_cents ASC \
             LIMIT $2 OFFSET $3",
        )
        .bind(&chain)
        .bind(limit)
        .bind(offset)
        .fetch_all(pool)
        .await
        .unwrap_or_default();

        let products: Vec<StoreProduct> = product_rows
            .into_iter()
            .map(|(id, name, brand, size, price, was_price, on_sale, snap, image, cat)| {
                StoreProduct {
                    canonical_id: id,
                    name,
                    brand,
                    size,
                    price_cents: price,
                    was_price_cents: was_price,
                    price_per_unit_cents: None,
                    unit_label: None,
                    on_sale,
                    snap_eligible: snap.unwrap_or(false),
                    snap_restricted_tx: false,
                    image_url: image,
                    category: cat,
                    equivalence_group_id: None,
                }
            })
            .collect();

        // Categories breakdown
        let cat_rows: Vec<(String, i64)> = sqlx::query_as(
            "SELECT COALESCE(cp.category, 'uncategorized'), COUNT(DISTINCT po.canonical_id) \
             FROM price_observation po \
             JOIN canonical_products cp ON cp.id::text = po.canonical_id \
             WHERE po.store_id = $1 AND po.observed_at >= NOW() - INTERVAL '7 days' \
             GROUP BY cp.category \
             ORDER BY COUNT(DISTINCT po.canonical_id) DESC \
             LIMIT 20",
        )
        .bind(&chain)
        .fetch_all(pool)
        .await
        .unwrap_or_default();

        let categories_list: Vec<CategoryCount> = cat_rows
            .into_iter()
            .map(|(cat, count)| CategoryCount {
                category: cat,
                count,
            })
            .collect();

        // Top deals (lowest priced on-sale items)
        let deal_rows: Vec<(String, String, Option<String>, i64, bool, Option<String>)> = sqlx::query_as(
            "SELECT cp.id::text, cp.name, cp.brand, po.price_cents::BIGINT, po.on_sale, cp.image_url \
             FROM price_observation po \
             JOIN canonical_products cp ON cp.id::text = po.canonical_id \
             WHERE po.store_id = $1 AND po.on_sale = true \
               AND po.observed_at >= NOW() - INTERVAL '7 days' \
             ORDER BY po.price_cents ASC \
             LIMIT 6",
        )
        .bind(&chain)
        .fetch_all(pool)
        .await
        .unwrap_or_default();

        let top_deals: Vec<StoreProduct> = deal_rows
            .into_iter()
            .map(|(id, name, brand, price, on_sale, image)| StoreProduct {
                canonical_id: id,
                name,
                brand,
                size: None,
                price_cents: price,
                was_price_cents: None,
                price_per_unit_cents: None,
                unit_label: None,
                on_sale,
                snap_eligible: false,
                snap_restricted_tx: false,
                image_url: image,
                category: None,
                equivalence_group_id: None,
            })
            .collect();

        let total_products_usize = total_products as usize;

        return Ok(Json(StoreProfileResponse {
            store,
            zip: None,
            stats: StoreStats {
                total_products,
                on_sale_count,
                snap_eligible_count: snap_count,
                snap_restricted_tx_count: 0,
                avg_price_cents,
                median_price_cents,
                price_index: 1.0,
                last_crawled_at,
            },
            top_deals,
            categories: categories_list,
            products,
            total_products: total_products_usize,
        }));
    }

    // Fallback: stub response when DB is unavailable
    Ok(Json(StoreProfileResponse {
        store,
        zip: None,
        stats: StoreStats {
            total_products: 0,
            on_sale_count: 0,
            snap_eligible_count: 0,
            snap_restricted_tx_count: 0,
            avg_price_cents: 0,
            median_price_cents: 0,
            price_index: 1.0,
            last_crawled_at: None,
        },
        top_deals: vec![],
        categories: vec![],
        products: vec![],
        total_products: 0,
    }))
}

pub async fn store_profile_zip(
    State(state): State<Arc<AppState>>,
    Path((chain, zip)): Path<(String, String)>,
    Query(params): Query<StoreProductsQuery>,
) -> Result<Json<StoreProfileResponse>, ApiError> {
    let mut response = store_profile(State(state), Path(chain), Query(params)).await?;
    response.0.zip = Some(zip);
    Ok(response)
}
