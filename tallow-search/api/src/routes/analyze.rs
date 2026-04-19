use axum::{Router, routing::post, Json, extract::State};
use axum::http::StatusCode;
use serde::Deserialize;
use std::collections::HashMap;

use crate::discovery;
use crate::engine::{analyze_response, adaptive_analyze, SiteAnalysis, AdaptiveAnalysis};
use crate::proxy::build_proxied_client;
use crate::state::AppState;

#[derive(Deserialize)]
pub struct AnalyzeRequest {
    pub url: String,
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/analyze", post(analyze))
        .route("/analyze/adaptive", post(analyze_adaptive))
}

async fn analyze(
    State(state): State<AppState>,
    Json(body): Json<AnalyzeRequest>,
) -> Result<Json<SiteAnalysis>, StatusCode> {
    let client = build_proxied_client(&state.config);

    let resp = client
        .get(&body.url)
        .send()
        .await
        .map_err(|e| {
            tracing::error!("analyze fetch error: {e}");
            StatusCode::BAD_GATEWAY
        })?;

    let status = resp.status().as_u16();

    let headers: HashMap<String, String> = resp
        .headers()
        .iter()
        .map(|(k, v)| (k.as_str().to_string(), v.to_str().unwrap_or("").to_string()))
        .collect();

    let body_text = resp.text().await.map_err(|e| {
        tracing::error!("analyze body read: {e}");
        StatusCode::BAD_GATEWAY
    })?;

    let analysis = analyze_response(&body.url, status, &headers, &body_text);

    Ok(Json(analysis))
}

async fn analyze_adaptive(
    State(state): State<AppState>,
    Json(body): Json<AnalyzeRequest>,
) -> Result<Json<AdaptiveAnalysis>, StatusCode> {
    let client = build_proxied_client(&state.config);

    let resp = client
        .get(&body.url)
        .send()
        .await
        .map_err(|e| {
            tracing::error!("adaptive analyze fetch error: {e}");
            StatusCode::BAD_GATEWAY
        })?;

    let status = resp.status().as_u16();

    let headers: HashMap<String, String> = resp
        .headers()
        .iter()
        .map(|(k, v)| (k.as_str().to_string(), v.to_str().unwrap_or("").to_string()))
        .collect();

    let body_text = resp.text().await.map_err(|e| {
        tracing::error!("adaptive analyze body read: {e}");
        StatusCode::BAD_GATEWAY
    })?;

    // Detect frameworks from HTML for discovery routing
    let lower = body_text.to_lowercase();
    let mut frameworks = Vec::new();
    if lower.contains("shopify") || lower.contains("cdn.shopify.com") {
        frameworks.push("Shopify".to_string());
    }
    if lower.contains("wp-content") || lower.contains("wp-includes") {
        frameworks.push("WordPress".to_string());
    }
    if lower.contains("woocommerce") {
        frameworks.push("WooCommerce".to_string());
    }

    // Run deep discovery probes in parallel against the site
    let disc = discovery::run_discovery(&client, &body.url, &frameworks).await;

    let analysis = adaptive_analyze(&body.url, status, &headers, &body_text, Some(&disc));

    Ok(Json(analysis))
}
