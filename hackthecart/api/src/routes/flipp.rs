//! GET /api/v1/flipp/search — proxy to Flipp weekly circular API.
//!
//! Flipp aggregates weekly sale prices from 2,000+ stores. The internal API at
//! `backflipp.wishabi.com` returns JSON with product deals — no auth required.

use std::sync::Arc;

use axum::extract::{Query, State};
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;

use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route("/flipp/search", get(flipp_search))
}

#[derive(Debug, Deserialize)]
pub struct FlippParams {
    /// Search query, e.g. "coke 12 pack"
    q: String,
    /// US postal code — defaults to 77406 (Houston / Fort Bend County).
    postal_code: Option<String>,
}

async fn flipp_search(
    State(state): State<Arc<AppState>>,
    Query(params): Query<FlippParams>,
) -> Json<serde_json::Value> {
    let zip = params.postal_code.unwrap_or_else(|| "77406".into());

    // Build a simple reqwest client (reuses the fastembed_client from AppState
    // which already has a 10 s timeout — good enough for an upstream proxy).
    let client = &state.fastembed_client;

    let url = format!(
        "https://backflipp.wishabi.com/flipp/items/search?locale=en-us&postal_code={}&q={}",
        urlencoding::encode(&zip),
        urlencoding::encode(&params.q),
    );

    match client.get(&url).send().await {
        Ok(resp) => {
            let body = resp.text().await.unwrap_or_default();
            match serde_json::from_str::<serde_json::Value>(&body) {
                Ok(json) => {
                    let items = json
                        .get("items")
                        .and_then(|i| i.as_array())
                        .cloned()
                        .unwrap_or_default();

                    let deals: Vec<serde_json::Value> = items
                        .iter()
                        .map(|item| {
                            // Compute discount percentage when both prices are available.
                            let sale = item
                                .get("current_price")
                                .and_then(|v| v.as_f64())
                                .or_else(|| {
                                    item.get("price")
                                        .and_then(|v| v.as_f64())
                                });
                            let original = item
                                .get("pre_price_text")
                                .and_then(|v| v.as_str())
                                .and_then(|s| {
                                    s.trim_start_matches('$')
                                        .replace(',', "")
                                        .parse::<f64>()
                                        .ok()
                                });
                            let discount = match (sale, original) {
                                (Some(s), Some(o)) if o > 0.0 => {
                                    let pct = ((o - s) / o * 100.0).round() as i64;
                                    if pct > 0 {
                                        Some(format!("{}% off", pct))
                                    } else {
                                        None
                                    }
                                }
                                _ => None,
                            };

                            // Format sale price as dollar string if numeric.
                            let sale_price_display = sale
                                .map(|s| format!("${:.2}", s))
                                .or_else(|| {
                                    item.get("price_text")
                                        .and_then(|v| v.as_str())
                                        .map(String::from)
                                })
                                .or_else(|| {
                                    item.get("sale_price")
                                        .and_then(|v| v.as_str())
                                        .map(String::from)
                                });

                            serde_json::json!({
                                "store": item.get("merchant").and_then(|m| m.as_str()).unwrap_or("Unknown"),
                                "product": item.get("name").and_then(|n| n.as_str()).unwrap_or(""),
                                "sale_price": sale_price_display,
                                "original_price": item.get("pre_price_text").and_then(|p| p.as_str()),
                                "discount": discount,
                                "valid_from": item.get("valid_from"),
                                "valid_to": item.get("valid_to"),
                                "image_url": item.get("image_url").and_then(|u| u.as_str()),
                                "flyer_name": item.get("flyer_type_name_slug"),
                                "description": item.get("description").and_then(|d| d.as_str()),
                            })
                        })
                        .collect();

                    Json(serde_json::json!({
                        "query": params.q,
                        "postal_code": zip,
                        "total_deals": deals.len(),
                        "deals": deals,
                        "source": "flipp"
                    }))
                }
                Err(_) => Json(serde_json::json!({
                    "error": "Failed to parse Flipp response",
                    "raw_length": body.len()
                })),
            }
        }
        Err(e) => Json(serde_json::json!({ "error": e.to_string() })),
    }
}
