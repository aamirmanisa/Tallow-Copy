//! GET /api/v1/product-search — ZIP-aware, per-store product price comparison.
//!
//! Given a product query and ZIP code, returns matching products grouped by store
//! with per-store pricing, brand colors, and a best-price highlight.

use std::sync::Arc;

use crate::error::ApiError;
use crate::state::AppState;
use axum::extract::{Query, State};
use axum::Json;
use serde::{Deserialize, Serialize};

// ── Store metadata ──

#[derive(Debug, Clone, Serialize)]
pub struct StoreInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub color: &'static str,
}

/// Resolve which stores serve a given ZIP code (Texas-focused initial mapping).
fn stores_for_zip(zip: &str) -> Vec<StoreInfo> {
    if zip.len() < 3 {
        return default_stores();
    }
    let prefix = &zip[..3];
    match prefix {
        // Houston metro (770–775)
        "770" | "771" | "772" | "773" | "774" | "775" => vec![
            StoreInfo { id: "heb", name: "H-E-B", color: "#E31837" },
            StoreInfo { id: "kroger", name: "Kroger", color: "#003B73" },
            StoreInfo { id: "walmart", name: "Walmart", color: "#0071CE" },
            StoreInfo { id: "target", name: "Target", color: "#CC0000" },
            StoreInfo { id: "costco", name: "Costco", color: "#E31837" },
            StoreInfo { id: "aldi", name: "Aldi", color: "#00568E" },
            StoreInfo { id: "walgreens", name: "Walgreens", color: "#E31837" },
            StoreInfo { id: "cvs", name: "CVS", color: "#CC0000" },
        ],
        // Austin metro (784–787)
        "784" | "785" | "786" | "787" => vec![
            StoreInfo { id: "heb", name: "H-E-B", color: "#E31837" },
            StoreInfo { id: "kroger", name: "Kroger", color: "#003B73" },
            StoreInfo { id: "walmart", name: "Walmart", color: "#0071CE" },
            StoreInfo { id: "target", name: "Target", color: "#CC0000" },
            StoreInfo { id: "randalls", name: "Randalls", color: "#CC0000" },
            StoreInfo { id: "wholefoods", name: "Whole Foods", color: "#00674B" },
        ],
        // San Antonio (780–782)
        "780" | "781" | "782" => vec![
            StoreInfo { id: "heb", name: "H-E-B", color: "#E31837" },
            StoreInfo { id: "walmart", name: "Walmart", color: "#0071CE" },
            StoreInfo { id: "target", name: "Target", color: "#CC0000" },
            StoreInfo { id: "costco", name: "Costco", color: "#E31837" },
            StoreInfo { id: "aldi", name: "Aldi", color: "#00568E" },
        ],
        // Dallas / Fort Worth (750–753, 760–763, 756)
        "750" | "751" | "752" | "753" | "760" | "761" | "762" | "763" | "756" => vec![
            StoreInfo { id: "kroger", name: "Kroger", color: "#003B73" },
            StoreInfo { id: "walmart", name: "Walmart", color: "#0071CE" },
            StoreInfo { id: "target", name: "Target", color: "#CC0000" },
            StoreInfo { id: "aldi", name: "Aldi", color: "#00568E" },
            StoreInfo { id: "costco", name: "Costco", color: "#E31837" },
            StoreInfo { id: "traderjoes", name: "Trader Joe's", color: "#BA1118" },
        ],
        _ => default_stores(),
    }
}

fn default_stores() -> Vec<StoreInfo> {
    vec![
        StoreInfo { id: "walmart", name: "Walmart", color: "#0071CE" },
        StoreInfo { id: "target", name: "Target", color: "#CC0000" },
        StoreInfo { id: "kroger", name: "Kroger", color: "#003B73" },
        StoreInfo { id: "costco", name: "Costco", color: "#E31837" },
        StoreInfo { id: "walgreens", name: "Walgreens", color: "#E31837" },
        StoreInfo { id: "cvs", name: "CVS", color: "#CC0000" },
    ]
}

// ── Request / Response types ──

#[derive(Debug, Deserialize)]
pub struct ProductSearchParams {
    pub q: String,
    pub zip: Option<String>,
    #[serde(default = "default_limit")]
    pub limit: usize,
}

fn default_limit() -> usize {
    5
}

#[derive(Debug, Serialize)]
pub struct ProductSearchResponse {
    pub query: String,
    pub zip: String,
    pub stores: Vec<StoreResult>,
    pub best_price: Option<BestPrice>,
}

#[derive(Debug, Serialize)]
pub struct StoreResult {
    pub store: String,
    pub store_id: String,
    pub store_color: String,
    pub products: Vec<ProductHit>,
}

#[derive(Debug, Serialize)]
pub struct ProductHit {
    pub title: String,
    pub price: String,
    pub price_cents: i64,
    pub unit_price: Option<String>,
    pub url: Option<String>,
    pub image_url: Option<String>,
    pub in_stock: bool,
}

#[derive(Debug, Serialize)]
pub struct BestPrice {
    pub store: String,
    pub store_id: String,
    pub price: String,
    pub price_cents: i64,
    pub savings: Option<String>,
}

// ── Handler ──

pub async fn product_search(
    State(state): State<Arc<AppState>>,
    Query(p): Query<ProductSearchParams>,
) -> Result<Json<ProductSearchResponse>, ApiError> {
    if p.q.trim().is_empty() {
        return Err(ApiError::BadRequest("missing required query `q`".into()));
    }

    let zip = p.zip.clone().unwrap_or_else(|| "77002".into());
    let stores = stores_for_zip(&zip);
    let limit = p.limit.min(10);

    let mut store_results: Vec<StoreResult> = Vec::with_capacity(stores.len());
    let mut global_best: Option<(String, String, i64)> = None; // (store_name, store_id, price_cents)
    let mut second_best_price: Option<i64> = None;

    // Query Meilisearch for each store
    for store_info in &stores {
        let products = search_store_products(&state, &p.q, store_info.id, limit).await;

        // Track global cheapest across stores
        if let Some(cheapest) = products.first() {
            match &global_best {
                None => {
                    global_best = Some((
                        store_info.name.to_string(),
                        store_info.id.to_string(),
                        cheapest.price_cents,
                    ));
                }
                Some((_, _, best_price)) => {
                    if cheapest.price_cents < *best_price {
                        second_best_price = Some(*best_price);
                        global_best = Some((
                            store_info.name.to_string(),
                            store_info.id.to_string(),
                            cheapest.price_cents,
                        ));
                    } else if second_best_price.is_none() || cheapest.price_cents < second_best_price.unwrap() {
                        second_best_price = Some(cheapest.price_cents);
                    }
                }
            }
        }

        if !products.is_empty() {
            store_results.push(StoreResult {
                store: store_info.name.to_string(),
                store_id: store_info.id.to_string(),
                store_color: store_info.color.to_string(),
                products,
            });
        }
    }

    // Sort store results: cheapest first
    store_results.sort_by_key(|sr| {
        sr.products.first().map(|p| p.price_cents).unwrap_or(i64::MAX)
    });

    let best_price = global_best.map(|(store, store_id, price_cents)| {
        let savings = second_best_price.map(|second| {
            let diff = second - price_cents;
            if diff > 0 {
                format!("${:.2} less than next cheapest", diff as f64 / 100.0)
            } else {
                "Same price as next cheapest".to_string()
            }
        });
        BestPrice {
            store,
            store_id,
            price: format!("${:.2}", price_cents as f64 / 100.0),
            price_cents,
            savings,
        }
    });

    Ok(Json(ProductSearchResponse {
        query: p.q.clone(),
        zip,
        stores: store_results,
        best_price,
    }))
}

/// Search Meilisearch for products at a specific store.
async fn search_store_products(
    state: &AppState,
    query: &str,
    store_id: &str,
    limit: usize,
) -> Vec<ProductHit> {
    // Try Meilisearch first
    match search_meili(state, query, store_id, limit).await {
        Ok(hits) if !hits.is_empty() => hits,
        Ok(_) => {
            // Meilisearch returned 0 results for this store -- try seed data
            search_seed_store(query, store_id, limit)
        }
        Err(e) => {
            tracing::debug!("meilisearch product-search for store={} failed: {}", store_id, e);
            search_seed_store(query, store_id, limit)
        }
    }
}

async fn search_meili(
    state: &AppState,
    query: &str,
    store_id: &str,
    limit: usize,
) -> Result<Vec<ProductHit>, anyhow::Error> {
    let index = state.meilisearch_client.index("products");

    // The `products` index stores one document per canonical product with a
    // `store_breakdown[]` array (one entry per store, each with its own price).
    // We therefore query across all stores and pull the requested store's price
    // from `store_breakdown` for each hit, instead of filtering by a top-level
    // `store_id` (which the documents don't carry).
    let mut q = index.search();
    q.with_query(query);
    q.with_limit(limit * 6); // oversample, then filter to the requested store
    q.with_sort(&["min_price_cents:asc"]);

    let results: meilisearch_sdk::search::SearchResults<serde_json::Value> =
        q.execute().await.map_err(|e| anyhow::anyhow!("meilisearch: {}", e))?;

    let mut hits: Vec<ProductHit> = Vec::new();
    for hit in results.hits {
        let v = hit.result;
        let name = v.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string();
        if name.is_empty() {
            continue;
        }
        // Find this store's entry in store_breakdown.
        let mut store_price_cents: Option<i64> = None;
        if let Some(sb) = v.get("store_breakdown").and_then(|x| x.as_array()) {
            for s in sb {
                if s.get("store_id").and_then(|x| x.as_str()) == Some(store_id) {
                    store_price_cents = s.get("price_cents").and_then(|x| x.as_i64());
                    break;
                }
            }
        }
        let Some(pc) = store_price_cents.filter(|pc| *pc > 0) else {
            continue; // this product has no price at the requested store
        };
        let ppu = v.get("price_per_unit_cents").and_then(|x| x.as_i64());

        hits.push(ProductHit {
            title: name,
            price: format!("${:.2}", pc as f64 / 100.0),
            price_cents: pc,
            unit_price: ppu.map(|p| format!("${:.2}/unit", p as f64 / 100.0)),
            url: v.get("url").and_then(|x| x.as_str()).map(String::from),
            image_url: v.get("image_url").and_then(|x| x.as_str()).map(String::from),
            in_stock: true,
        });
        if hits.len() >= limit {
            break;
        }
    }
    // Cheapest first so `first()` is the store's best price.
    hits.sort_by_key(|h| h.price_cents);
    Ok(hits)
}

/// Fallback: search in-memory seed data filtered by store.
fn search_seed_store(query: &str, store_id: &str, limit: usize) -> Vec<ProductHit> {
    let seed = &crate::seed::SEED;
    let lower = query.to_lowercase();

    let mut results: Vec<ProductHit> = Vec::new();

    for group in &seed.equivalence_groups {
        // Check text match
        let text_match = group.name.to_lowercase().contains(&lower)
            || group.product_ids.iter().any(|pid| {
                seed.products_by_id.get(pid).map_or(false, |pr| {
                    pr.name.to_lowercase().contains(&lower)
                        || pr.brand.to_lowercase().contains(&lower)
                })
            });
        if !text_match {
            continue;
        }

        // Check if this group has prices from the requested store
        for pid in &group.product_ids {
            if let Some(prices) = seed.prices_by_product.get(pid) {
                for sp in prices {
                    if sp.store_id == store_id {
                        let product_name = seed
                            .products_by_id
                            .get(pid)
                            .map(|p| p.name.clone())
                            .unwrap_or_else(|| group.name.clone());

                        results.push(ProductHit {
                            title: product_name,
                            price: format!("${:.2}", sp.price_cents as f64 / 100.0),
                            price_cents: sp.price_cents,
                            unit_price: None,
                            url: None,
                            image_url: seed
                                .products_by_id
                                .get(pid)
                                .and_then(|p| {
                                    if p.image_url.is_empty() {
                                        None
                                    } else {
                                        Some(p.image_url.clone())
                                    }
                                }),
                            in_stock: true,
                        });
                        break; // one price per product per store
                    }
                }
            }
        }

        if results.len() >= limit {
            break;
        }
    }

    results.sort_by_key(|r| r.price_cents);
    results.truncate(limit);
    results
}
