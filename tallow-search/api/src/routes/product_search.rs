use axum::{Router, routing::get, Json, extract::{State, Query}};
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};

use crate::state::AppState;

#[derive(Deserialize)]
pub struct ProductSearchQuery {
    pub q: String,
    #[serde(default)]
    pub zip: Option<String>,
    pub limit: Option<usize>,
    pub offset: Option<usize>,
}

#[derive(Serialize, Clone)]
pub struct StorePrice {
    pub store_id: String,
    pub store_name: String,
    pub price: String,
    pub price_cents: i64,
    pub on_sale: bool,
}

#[derive(Serialize)]
pub struct ProductResult {
    pub name: String,
    pub brand: Option<String>,
    pub category_path: Option<String>,
    pub image_url: Option<String>,
    pub best_price: Option<String>,
    pub best_price_cents: Option<i64>,
    pub snap_eligible: bool,
    pub dietary_tags: Vec<String>,
    pub stores: Vec<StorePrice>,
    pub source: String,
}

#[derive(Serialize)]
pub struct ProductSearchResponse {
    pub total: i64,
    pub results: Vec<ProductResult>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub took_ms: Option<usize>,
}

pub fn routes() -> Router<AppState> {
    Router::new().route("/product-search", get(product_search))
}

/// Query HackTheCart's Meilisearch index for grocery products.
async fn search_hackthecart(
    config: &crate::config::Config,
    query: &str,
    limit: usize,
    offset: usize,
) -> (Vec<ProductResult>, i64, usize) {
    let url = format!(
        "{}/indexes/{}/search",
        config.htc_meili_url.trim_end_matches('/'),
        config.htc_meili_index,
    );

    let body = serde_json::json!({
        "q": query,
        "limit": limit,
        "offset": offset,
        "attributesToRetrieve": [
            "name", "brand", "category_path", "min_price_cents",
            "max_price_cents", "store_breakdown", "snap_eligible",
            "image_url", "dietary_tags"
        ],
    });

    let client = reqwest::Client::new();
    let mut req = client.post(&url).json(&body);
    if !config.htc_meili_key.is_empty() {
        req = req.header("Authorization", format!("Bearer {}", config.htc_meili_key));
    }

    let resp = match req.send().await {
        Ok(r) => r,
        Err(e) => {
            tracing::warn!("HackTheCart Meilisearch request failed: {e}");
            return (vec![], 0, 0);
        }
    };

    if !resp.status().is_success() {
        let status = resp.status();
        let body_text = resp.text().await.unwrap_or_default();
        tracing::warn!("HackTheCart Meilisearch returned {status}: {body_text}");
        return (vec![], 0, 0);
    }

    let json: serde_json::Value = match resp.json().await {
        Ok(j) => j,
        Err(_) => return (vec![], 0, 0),
    };

    let took_ms = json.get("processingTimeMs")
        .and_then(|v| v.as_u64())
        .unwrap_or(0) as usize;

    let total = json.get("estimatedTotalHits")
        .and_then(|v| v.as_i64())
        .unwrap_or(0);

    let hits = match json.get("hits").and_then(|v| v.as_array()) {
        Some(h) => h,
        None => return (vec![], total, took_ms),
    };

    let results: Vec<ProductResult> = hits.iter().filter_map(|hit| {
        let name = hit.get("name")?.as_str()?.to_string();
        let brand = hit.get("brand").and_then(|v| v.as_str()).map(|s| s.to_string());
        let category_path = hit.get("category_path").and_then(|v| v.as_str()).map(|s| s.to_string());
        let image_url = hit.get("image_url").and_then(|v| v.as_str()).map(|s| s.to_string());
        let snap_eligible = hit.get("snap_eligible").and_then(|v| v.as_bool()).unwrap_or(false);

        let dietary_tags: Vec<String> = hit.get("dietary_tags")
            .and_then(|v| v.as_array())
            .map(|arr| arr.iter().filter_map(|t| t.as_str().map(|s| s.to_string())).collect())
            .unwrap_or_default();

        // Parse store_breakdown into per-store prices
        let stores: Vec<StorePrice> = hit.get("store_breakdown")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter().filter_map(|entry| {
                    let store_id = entry.get("store_id")
                        .and_then(|v| v.as_str())
                        .unwrap_or("unknown")
                        .to_string();
                    let store_name = entry.get("store_name")
                        .and_then(|v| v.as_str())
                        .unwrap_or("Unknown")
                        .to_string();
                    let price_cents = entry.get("price_cents")
                        .and_then(|v| v.as_i64())
                        .unwrap_or(0);
                    let on_sale = entry.get("on_sale")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);

                    Some(StorePrice {
                        store_id,
                        store_name,
                        price: format!("${:.2}", price_cents as f64 / 100.0),
                        price_cents,
                        on_sale,
                    })
                }).collect()
            })
            .unwrap_or_default();

        // Best price = min across all stores
        let best_price_cents = hit.get("min_price_cents")
            .and_then(|v| v.as_i64())
            .or_else(|| stores.iter().map(|s| s.price_cents).min());
        let best_price = best_price_cents.map(|c| format!("${:.2}", c as f64 / 100.0));

        Some(ProductResult {
            name,
            brand,
            category_path,
            image_url,
            best_price,
            best_price_cents,
            snap_eligible,
            dietary_tags,
            stores,
            source: "hackthecart".to_string(),
        })
    }).collect();

    (results, total, took_ms)
}

async fn product_search(
    State(state): State<AppState>,
    Query(params): Query<ProductSearchQuery>,
) -> Result<Json<ProductSearchResponse>, StatusCode> {
    let limit = params.limit.unwrap_or(20).min(100);
    let offset = params.offset.unwrap_or(0);

    let (results, total, took_ms) = search_hackthecart(
        &state.config,
        &params.q,
        limit,
        offset,
    ).await;

    Ok(Json(ProductSearchResponse {
        total,
        results,
        took_ms: Some(took_ms),
    }))
}
