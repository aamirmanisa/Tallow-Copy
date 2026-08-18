//! GET /api/v1/search — main SERP endpoint backed by Meilisearch.
//!
//! Spec: docs/superpowers/plans/2026-04-06-hackthecart-search-engine.md (W3-T4).
//!
//! NOTE(W3-T10): This route is designed to call
//! `state.meilisearch_client.index("products").search()`. Task W3-T10 is
//! responsible for adding `meilisearch_client: meilisearch_sdk::Client` to
//! `AppState`. Until that lands, this handler returns an empty result set
//! (with the correct response shape) so the route, query parsing, and tests
//! all work end-to-end. Once T10 lands, swap the stub block for the real
//! Meilisearch call — see the `TODO(W3-T10)` marker below.

use std::sync::Arc;

use crate::error::ApiError;
use crate::state::AppState;
use axum::extract::{Query, State};
use axum::Json;
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct SearchParams {
    pub q: String,
    pub zip: Option<String>,
    pub radius_mi: Option<f64>,
    pub sort: Option<String>,
    pub filter: Option<String>,
    #[serde(default = "default_limit")]
    pub limit: usize,
    #[serde(default)]
    pub offset: usize,
    pub locale: Option<String>,
}

fn default_limit() -> usize {
    20
}

#[derive(Debug, Serialize)]
pub struct SearchResponse {
    pub query: String,
    pub locale: String,
    pub total_estimated: usize,
    pub took_ms: u64,
    pub groups: Vec<GroupResult>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct GroupResult {
    pub equivalence_group_id: String,
    pub name: String,
    pub category_path: String,
    pub price_range: PriceRange,
    pub price_per_unit_cents: Option<i64>,
    pub snap_eligible: bool,
    pub dietary_tags: Vec<String>,
    pub image_url: Option<String>,
    pub store_breakdown: Vec<StoreBreakdown>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PriceRange {
    pub min_cents: i64,
    pub max_cents: i64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct StoreBreakdown {
    pub store_id: String,
    pub store_name: String,
    pub price_cents: i64,
    pub on_sale: bool,
}

/// Resolve the Meilisearch sort vector for a given `sort` query param.
fn resolve_sort(sort: Option<&str>) -> Vec<String> {
    match sort {
        Some("price_asc") => vec!["min_price_cents:asc".into()],
        Some("price_desc") => vec!["min_price_cents:desc".into()],
        Some("ppu") => vec!["price_per_unit_cents:asc".into()],
        Some("trending") => vec!["trending_delta_7d:desc".into()],
        _ => vec!["popularity_score:desc".into()],
    }
}

/// Build the Meilisearch filter expression from the `filter` query param.
fn build_filter(p: &SearchParams) -> String {
    let mut parts: Vec<String> = vec![];
    if let Some(f) = &p.filter {
        if !f.is_empty() {
            parts.push(f.clone());
        }
    }
    parts.join(" AND ")
}

/// Query Meilisearch products index.
async fn search_meilisearch(
    state: &AppState,
    p: &SearchParams,
    filter_string: &str,
    sort_vec: &[String],
) -> Result<(Vec<GroupResult>, usize), anyhow::Error> {
    let index = state.meilisearch_client.index("products");
    let mut query = index.search();
    query.with_query(&p.q);
    query.with_limit(p.limit);
    query.with_offset(p.offset);
    if !filter_string.is_empty() {
        query.with_filter(filter_string);
    }
    let sort_refs: Vec<&str> = sort_vec.iter().map(|s| s.as_str()).collect();
    if !sort_refs.is_empty() {
        query.with_sort(&sort_refs);
    }

    let results: meilisearch_sdk::search::SearchResults<serde_json::Value> = query
        .execute()
        .await
        .map_err(|e| anyhow::anyhow!("meilisearch: {}", e))?;

    let groups: Vec<GroupResult> = results
        .hits
        .into_iter()
        .filter_map(|hit| {
            let v = hit.result;
            Some(GroupResult {
                equivalence_group_id: v.get("equivalence_group_id")?.as_str()?.to_string(),
                name: v.get("name")?.as_str()?.to_string(),
                category_path: v
                    .get("category_path")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string(),
                price_range: PriceRange {
                    min_cents: v.get("min_price_cents").and_then(|x| x.as_i64()).unwrap_or(0),
                    max_cents: v.get("max_price_cents").and_then(|x| x.as_i64()).unwrap_or(0),
                },
                price_per_unit_cents: v.get("price_per_unit_cents").and_then(|x| x.as_i64()),
                snap_eligible: v.get("snap_eligible").and_then(|x| x.as_bool()).unwrap_or(false),
                dietary_tags: v
                    .get("dietary_tags")
                    .and_then(|x| x.as_array())
                    .map(|a| {
                        a.iter()
                            .filter_map(|s| s.as_str().map(String::from))
                            .collect()
                    })
                    .unwrap_or_default(),
                image_url: v.get("image_url").and_then(|x| x.as_str()).map(String::from),
                store_breakdown: v
                    .get("store_breakdown")
                    .and_then(|x| x.as_array())
                    .map(|a| {
                        a.iter()
                            .filter_map(|s| {
                                serde_json::from_value::<StoreBreakdown>(s.clone()).ok()
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
            })
        })
        .collect();

    let total_estimated = results.estimated_total_hits.unwrap_or(0);
    Ok((groups, total_estimated))
}

/// In-memory seed data search — used when both Meilisearch and Postgres are unavailable.
fn search_seed(p: &SearchParams) -> (Vec<GroupResult>, usize) {
    let seed = &crate::seed::SEED;
    let is_wildcard = p.q.trim() == "*";
    let lower = p.q.to_lowercase();

    let matching_groups: Vec<&crate::seed::SeedEquivalenceGroup> = seed
        .equivalence_groups
        .iter()
        .filter(|g| {
            is_wildcard || g.name.to_lowercase().contains(&lower) || {
                // Also match product names/brands within the group
                g.product_ids.iter().any(|pid| {
                    seed.products_by_id.get(pid).map_or(false, |p| {
                        p.name.to_lowercase().contains(&lower)
                            || p.brand.to_lowercase().contains(&lower)
                            || p.category.to_lowercase().contains(&lower)
                    })
                })
            }
        })
        .skip(p.offset)
        .take(p.limit)
        .collect();

    let total = if is_wildcard {
        seed.equivalence_groups.len()
    } else {
        // Approximate — count all matches
        seed.equivalence_groups.iter().filter(|g| {
            g.name.to_lowercase().contains(&lower) || g.product_ids.iter().any(|pid| {
                seed.products_by_id.get(pid).map_or(false, |p| {
                    p.name.to_lowercase().contains(&lower)
                        || p.brand.to_lowercase().contains(&lower)
                })
            })
        }).count()
    };

    let groups: Vec<GroupResult> = matching_groups.iter().map(|g| {
        // Build store breakdown from seed prices
        let mut store_breakdown: Vec<StoreBreakdown> = Vec::new();
        for pid in &g.product_ids {
            if let Some(prices) = seed.prices_by_product.get(pid) {
                for sp in prices {
                    if !store_breakdown.iter().any(|s| s.store_id == sp.store_id) {
                        let store_name = crate::seed::STORES.iter()
                            .find(|(id, _)| *id == sp.store_id)
                            .map(|(_, name)| name.to_string())
                            .unwrap_or_else(|| sp.store_id.clone());
                        store_breakdown.push(StoreBreakdown {
                            store_id: sp.store_id.clone(),
                            store_name,
                            price_cents: sp.price_cents,
                            on_sale: sp.on_sale,
                        });
                    }
                }
            }
        }
        store_breakdown.sort_by_key(|s| s.price_cents);

        let min_cents = store_breakdown.iter().map(|s| s.price_cents).min().unwrap_or(0);
        let max_cents = store_breakdown.iter().map(|s| s.price_cents).max().unwrap_or(0);

        // Get first product for metadata
        let first_product = g.product_ids.first()
            .and_then(|id| seed.products_by_id.get(id));

        GroupResult {
            equivalence_group_id: g.id.clone(),
            name: g.name.clone(),
            category_path: g.category_path.join("."),
            price_range: PriceRange { min_cents, max_cents },
            price_per_unit_cents: None,
            snap_eligible: first_product.map(|p| p.snap_eligible).unwrap_or(false),
            dietary_tags: first_product.map(|p| p.dietary_tags.clone()).unwrap_or_default(),
            image_url: first_product.and_then(|p| if p.image_url.is_empty() { None } else { Some(p.image_url.clone()) }),
            store_breakdown,
        }
    }).collect();

    (groups, total)
}

/// Postgres fallback: query equivalence_group + price_observation when
/// Meilisearch is unavailable.
async fn search_postgres(
    state: &AppState,
    p: &SearchParams,
) -> Result<(Vec<GroupResult>, usize), ApiError> {
    let pool = match state.pool.as_ref() {
        Some(p) => p,
        None => return Ok(search_seed(p)), // No DB — use in-memory seed data
    };

    let is_wildcard = p.q.trim() == "*";
    let limit = p.limit.min(100) as i64;
    let offset = p.offset as i64;

    // Query equivalence groups, joining price data for price_range and store breakdown.
    let rows: Vec<(String, String, Vec<String>, Option<bool>)> = if is_wildcard {
        sqlx::query_as(
            "SELECT eg.id, eg.name, eg.category_path, se.snap_eligible \
             FROM equivalence_group eg \
             LEFT JOIN LATERAL ( \
                SELECT snap_eligible FROM snap_eligibility \
                WHERE canonical_product_id::text = ANY(eg.canonical_ids) LIMIT 1 \
             ) se ON true \
             ORDER BY eg.name \
             LIMIT $1 OFFSET $2",
        )
        .bind(limit)
        .bind(offset)
        .fetch_all(pool)
        .await
        .unwrap_or_default()
    } else {
        sqlx::query_as(
            "SELECT eg.id, eg.name, eg.category_path, se.snap_eligible \
             FROM equivalence_group eg \
             LEFT JOIN LATERAL ( \
                SELECT snap_eligible FROM snap_eligibility \
                WHERE canonical_product_id::text = ANY(eg.canonical_ids) LIMIT 1 \
             ) se ON true \
             WHERE eg.name ILIKE '%' || $1 || '%' \
             ORDER BY similarity(lower(eg.name), lower($1)) DESC, eg.name \
             LIMIT $2 OFFSET $3",
        )
        .bind(&p.q)
        .bind(limit)
        .bind(offset)
        .fetch_all(pool)
        .await
        .unwrap_or_default()
    };

    let total_count: i64 = if is_wildcard {
        sqlx::query_scalar("SELECT COUNT(*) FROM equivalence_group")
            .fetch_one(pool)
            .await
            .unwrap_or(0)
    } else {
        sqlx::query_scalar(
            "SELECT COUNT(*) FROM equivalence_group WHERE name ILIKE '%' || $1 || '%'",
        )
        .bind(&p.q)
        .fetch_one(pool)
        .await
        .unwrap_or(0)
    };

    let mut groups = Vec::with_capacity(rows.len());
    for (eg_id, eg_name, cat_path, snap) in &rows {
        // Get price range and store breakdown for this equivalence group
        let price_rows: Vec<(String, String, i64, bool)> = sqlx::query_as(
            "SELECT po.store_id, \
                    COALESCE(s.name, po.store_id) AS store_name, \
                    MIN(po.price_cents)::BIGINT AS price_cents, \
                    bool_or(po.on_sale) AS on_sale \
             FROM price_observation po \
             LEFT JOIN stores s ON s.chain = po.store_id OR s.id::text = po.store_id \
             WHERE po.canonical_id = ANY( \
                SELECT unnest(canonical_ids) FROM equivalence_group WHERE id = $1 \
             ) \
             AND po.observed_at >= NOW() - INTERVAL '7 days' \
             GROUP BY po.store_id, s.name \
             ORDER BY price_cents ASC \
             LIMIT 10",
        )
        .bind(eg_id)
        .fetch_all(pool)
        .await
        .unwrap_or_default();

        let store_breakdown: Vec<StoreBreakdown> = price_rows
            .iter()
            .map(|(sid, sname, price, sale)| StoreBreakdown {
                store_id: sid.clone(),
                store_name: sname.clone(),
                price_cents: *price,
                on_sale: *sale,
            })
            .collect();

        let min_cents = store_breakdown.iter().map(|s| s.price_cents).min().unwrap_or(0);
        let max_cents = store_breakdown.iter().map(|s| s.price_cents).max().unwrap_or(0);

        groups.push(GroupResult {
            equivalence_group_id: eg_id.clone(),
            name: eg_name.clone(),
            category_path: cat_path.join("."),
            price_range: PriceRange { min_cents, max_cents },
            price_per_unit_cents: None,
            snap_eligible: snap.unwrap_or(false),
            dietary_tags: vec![],
            image_url: None,
            store_breakdown,
        });
    }

    Ok((groups, total_count as usize))
}

pub async fn search(
    State(state): State<Arc<AppState>>,
    Query(p): Query<SearchParams>,
) -> Result<Json<SearchResponse>, ApiError> {
    let started = std::time::Instant::now();

    if p.q.trim().is_empty() {
        return Err(ApiError::BadRequest("missing required query `q`".into()));
    }

    let locale = p.locale.clone().unwrap_or_else(|| "en-US".into());
    let filter_string = build_filter(&p);
    let sort_vec = resolve_sort(p.sort.as_deref());

    // Try Meilisearch first; fall back to Postgres if unavailable.
    let (groups, total_estimated) = match search_meilisearch(&state, &p, &filter_string, &sort_vec).await {
        Ok(result) => result,
        Err(e) => {
            tracing::warn!("meilisearch search failed, falling back to postgres: {}", e);
            search_postgres(&state, &p).await?
        }
    };

    Ok(Json(SearchResponse {
        query: p.q,
        locale,
        total_estimated,
        took_ms: started.elapsed().as_millis() as u64,
        groups,
    }))
}

/// Handler for `GET /product/{slug}` (registered in `lib.rs`).
///
/// The route was wired up in `lib.rs` but the implementation was never written.
/// Return a 501 until a real detail handler is implemented (kept minimal so the
/// crate compiles; this is NOT invented data — it intentionally does nothing).
pub async fn product_detail(
    axum::extract::Path(_slug): axum::extract::Path<String>,
) -> impl axum::response::IntoResponse {
    (
        axum::http::StatusCode::NOT_IMPLEMENTED,
        "product detail endpoint not yet implemented",
    )
}
