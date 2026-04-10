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

    // Query Meilisearch products index via the SDK client on AppState.
    let index = state.meilisearch_client.index("products");
    let mut query = index.search();
    query.with_query(&p.q);
    query.with_limit(p.limit);
    query.with_offset(p.offset);
    if !filter_string.is_empty() {
        query.with_filter(&filter_string);
    }
    let sort_refs: Vec<&str> = sort_vec.iter().map(|s| s.as_str()).collect();
    if !sort_refs.is_empty() {
        query.with_sort(&sort_refs);
    }

    let results: meilisearch_sdk::search::SearchResults<serde_json::Value> = query
        .execute()
        .await
        .map_err(|e| ApiError::Internal(anyhow::anyhow!("meilisearch: {}", e)))?;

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

    Ok(Json(SearchResponse {
        query: p.q,
        locale,
        total_estimated,
        took_ms: started.elapsed().as_millis() as u64,
        groups,
    }))
}
