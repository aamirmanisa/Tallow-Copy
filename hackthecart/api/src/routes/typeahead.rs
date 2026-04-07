//! GET /api/v1/search/typeahead — autocomplete cards for the SERP search box.
//!
//! Spec: docs/superpowers/plans/2026-04-06-hackthecart-search-engine.md (W3-T5).
//!
//! Target latency: p95 < 60ms. Returns three parallel lanes:
//! - `categories` — category cards with thumbnails (Walmart-style)
//! - `recipes` — recipe cards that match the query
//! - `suggested_searches` — text chip suggestions
//!
//! Backed by a dedicated Meilisearch `typeahead` index. Until that index is
//! populated (Wave 2/3 indexer work), this handler returns empty lanes with
//! the correct response shape so clients and integration tests work
//! end-to-end. The real Meilisearch call is kept as a commented-out block
//! below — uncomment once the `typeahead` index is live.

use std::sync::Arc;

use crate::error::ApiError;
use crate::state::AppState;
use axum::extract::{Query, State};
use axum::Json;
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct TypeaheadParams {
    pub q: String,
    #[serde(default = "default_limit")]
    pub limit: usize,
}

fn default_limit() -> usize {
    6
}

#[derive(Debug, Serialize)]
pub struct TypeaheadResponse {
    pub query: String,
    pub categories: Vec<Card>,
    pub recipes: Vec<Card>,
    pub suggested_searches: Vec<String>,
    pub took_ms: u64,
}

#[derive(Debug, Serialize)]
pub struct Card {
    pub id: String,
    pub kind: String,
    pub label: String,
    pub thumb_url: Option<String>,
}

pub async fn typeahead(
    State(_state): State<Arc<AppState>>,
    Query(p): Query<TypeaheadParams>,
) -> Result<Json<TypeaheadResponse>, ApiError> {
    let started = std::time::Instant::now();

    if p.q.trim().is_empty() {
        return Err(ApiError::BadRequest("missing required query `q`".into()));
    }

    // TODO(W3-T5 follow-up): replace this stub block with the real Meilisearch
    // call once the `typeahead` index exists. The contract:
    //
    //     let mut q = state.meilisearch_client.index("typeahead").search();
    //     q.with_query(&p.q).with_limit(p.limit * 3);
    //     let res: meilisearch_sdk::SearchResults<serde_json::Value> =
    //         q.execute().await
    //             .map_err(|e| ApiError::Internal(anyhow::anyhow!("meili: {}", e)))?;
    //     for hit in res.hits {
    //         let v = hit.result;
    //         let kind = v.get("kind").and_then(|x| x.as_str()).unwrap_or("");
    //         let card = Card {
    //             id: v.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string(),
    //             kind: kind.to_string(),
    //             label: v.get("label").and_then(|x| x.as_str()).unwrap_or("").to_string(),
    //             thumb_url: v.get("thumb_url").and_then(|x| x.as_str()).map(String::from),
    //         };
    //         match kind {
    //             "category" if categories.len() < p.limit => categories.push(card),
    //             "recipe"   if recipes.len() < p.limit    => recipes.push(card),
    //             "search"   if suggested.len() < p.limit  => suggested.push(card.label),
    //             _ => {}
    //         }
    //     }
    let categories: Vec<Card> = Vec::new();
    let recipes: Vec<Card> = Vec::new();
    let suggested_searches: Vec<String> = Vec::new();

    Ok(Json(TypeaheadResponse {
        query: p.q,
        categories,
        recipes,
        suggested_searches,
        took_ms: started.elapsed().as_millis() as u64,
    }))
}
