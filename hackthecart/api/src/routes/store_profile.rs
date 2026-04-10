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
    State(_state): State<Arc<AppState>>,
) -> Result<Json<StoreListResponse>, ApiError> {
    // Stub: return the 12 Houston stores with placeholder stats.
    // Once the database is populated, this queries canonical_product
    // grouped by store_id with COUNT, AVG price, category breakdown.
    let stores = vec![
        store_stub("heb", "H-E-B", 90, true, vec!["Favor", "Shipt"]),
        store_stub("kroger", "Kroger", 100, true, vec!["Instacart", "Shipt"]),
        store_stub("walmart", "Walmart", 80, true, vec!["Walmart+"]),
        store_stub("target", "Target", 30, true, vec!["Shipt"]),
        store_stub("aldi", "Aldi", 30, true, vec!["Instacart"]),
        store_stub("sams", "Sam's Club", 10, true, vec!["Instacart"]),
        store_stub("costco", "Costco", 10, true, vec!["Instacart"]),
        store_stub("wholefoods", "Whole Foods", 10, true, vec!["Amazon Fresh"]),
        store_stub("sprouts", "Sprouts", 10, true, vec!["Instacart"]),
        store_stub("traderjoes", "Trader Joe's", 5, false, vec![]),
        store_stub("fiesta", "Fiesta Mart", 40, true, vec!["Instacart"]),
        store_stub("hmart", "H Mart", 3, false, vec![]),
    ];
    let total = stores.len();
    Ok(Json(StoreListResponse { stores, total }))
}

fn store_stub(id: &str, name: &str, locs: i64, snap: bool, delivery: Vec<&str>) -> StoreSummary {
    StoreSummary {
        store_id: id.to_string(),
        name: name.to_string(),
        logo_url: None,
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
    State(_state): State<Arc<AppState>>,
    Path(chain): Path<String>,
    Query(params): Query<StoreProductsQuery>,
) -> Result<Json<StoreProfileResponse>, ApiError> {
    // Validate chain exists
    let store = match chain.as_str() {
        "heb" => store_stub("heb", "H-E-B", 90, true, vec!["Favor", "Shipt"]),
        "kroger" => store_stub("kroger", "Kroger", 100, true, vec!["Instacart", "Shipt"]),
        "walmart" => store_stub("walmart", "Walmart", 80, true, vec!["Walmart+"]),
        "target" => store_stub("target", "Target", 30, true, vec!["Shipt"]),
        "aldi" => store_stub("aldi", "Aldi", 30, true, vec!["Instacart"]),
        "sams" => store_stub("sams", "Sam's Club", 10, true, vec!["Instacart"]),
        "costco" => store_stub("costco", "Costco", 10, true, vec!["Instacart"]),
        "wholefoods" => store_stub("wholefoods", "Whole Foods", 10, true, vec!["Amazon Fresh"]),
        "sprouts" => store_stub("sprouts", "Sprouts", 10, true, vec!["Instacart"]),
        "traderjoes" => store_stub("traderjoes", "Trader Joe's", 5, false, vec![]),
        "fiesta" => store_stub("fiesta", "Fiesta Mart", 40, true, vec!["Instacart"]),
        "hmart" => store_stub("hmart", "H Mart", 3, false, vec![]),
        _ => return Err(ApiError::NotFound(format!("store '{}' not found", chain))),
    };

    // Stub response — in production this queries price_observation +
    // canonical_product + equivalence_group filtered by store_id,
    // applies search/category/sort/sale/snap filters, and paginates.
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
