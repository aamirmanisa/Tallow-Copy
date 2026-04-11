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
    State(state): State<Arc<AppState>>,
    Query(p): Query<TypeaheadParams>,
) -> Result<Json<TypeaheadResponse>, ApiError> {
    let started = std::time::Instant::now();

    if p.q.trim().is_empty() {
        return Err(ApiError::BadRequest("missing required query `q`".into()));
    }

    // Query Meilisearch typeahead index for category/recipe/search cards.
    let mut categories: Vec<Card> = Vec::new();
    let mut recipes: Vec<Card> = Vec::new();
    let mut suggested_searches: Vec<String> = Vec::new();

    let index = state.meilisearch_client.index("typeahead");
    let mut query = index.search();
    query.with_query(&p.q);
    query.with_limit(p.limit * 3); // fetch 3x to fill all 3 lanes

    match query.execute::<serde_json::Value>().await {
        Ok(res) => {
            for hit in res.hits {
                let v = hit.result;
                let kind = v.get("kind").and_then(|x| x.as_str()).unwrap_or("");
                let card = Card {
                    id: v.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    kind: kind.to_string(),
                    label: v.get("label").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    thumb_url: v.get("thumb_url").and_then(|x| x.as_str()).map(String::from),
                };
                match kind {
                    "category" if categories.len() < p.limit => categories.push(card),
                    "recipe" if recipes.len() < p.limit => recipes.push(card),
                    "search" if suggested_searches.len() < p.limit => {
                        suggested_searches.push(card.label)
                    }
                    _ => {}
                }
            }
        }
        Err(e) => {
            tracing::warn!("typeahead meilisearch query failed, trying fallback: {}", e);
            if let Some(pool) = state.pool.as_ref() {
                // Postgres fallback
                let rows: Vec<(String,)> = sqlx::query_as(
                    "SELECT DISTINCT name FROM equivalence_group \
                     WHERE name ILIKE '%' || $1 || '%' \
                     ORDER BY length(name) LIMIT $2",
                )
                .bind(&p.q).bind(p.limit as i64)
                .fetch_all(pool).await.unwrap_or_default();
                suggested_searches = rows.into_iter().map(|(n,)| n).collect();

                let cat_rows: Vec<(String, String)> = sqlx::query_as(
                    "SELECT DISTINCT category_path[1], category_path[1] \
                     FROM equivalence_group \
                     WHERE array_to_string(category_path, ' ') ILIKE '%' || $1 || '%' \
                     LIMIT $2",
                )
                .bind(&p.q).bind(p.limit as i64)
                .fetch_all(pool).await.unwrap_or_default();
                categories = cat_rows.into_iter().map(|(id, label)| Card {
                    id, kind: "category".into(), label, thumb_url: None,
                }).collect();

                let recipe_rows: Vec<(String, String)> = sqlx::query_as(
                    "SELECT id::text, name FROM recipes \
                     WHERE name ILIKE '%' || $1 || '%' \
                     ORDER BY rating_value DESC NULLS LAST LIMIT $2",
                )
                .bind(&p.q).bind(p.limit as i64)
                .fetch_all(pool).await.unwrap_or_default();
                recipes = recipe_rows.into_iter().map(|(id, label)| Card {
                    id, kind: "recipe".into(), label, thumb_url: None,
                }).collect();
            } else {
                // In-memory seed fallback (no DB, no Meilisearch)
                let seed = &crate::seed::SEED;
                let lower = p.q.to_lowercase();
                suggested_searches = seed.equivalence_groups.iter()
                    .filter(|g| g.name.to_lowercase().contains(&lower))
                    .take(p.limit)
                    .map(|g| g.name.clone())
                    .collect();
                categories = seed.products.iter()
                    .filter(|pr| pr.category.to_lowercase().contains(&lower))
                    .map(|pr| pr.category.clone())
                    .collect::<std::collections::HashSet<_>>()
                    .into_iter()
                    .take(p.limit)
                    .map(|cat| Card { id: cat.clone(), kind: "category".into(), label: cat, thumb_url: None })
                    .collect();
            }
        }
    }

    Ok(Json(TypeaheadResponse {
        query: p.q,
        categories,
        recipes,
        suggested_searches,
        took_ms: started.elapsed().as_millis() as u64,
    }))
}
