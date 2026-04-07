use axum::{extract::{Query, State}, routing::get, Json, Router};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::error::ApiError;
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route("/products/facet-search", get(facet_search))
}

#[derive(Debug, Deserialize, Default)]
pub struct FacetQuery {
    pub q: Option<String>,
    pub store: Option<String>,
    pub brand: Option<String>,
    pub category: Option<String>,
    pub min_price: Option<i64>,
    pub max_price: Option<i64>,
    pub on_sale: Option<bool>,
    pub in_stock: Option<bool>,
    pub vegan: Option<bool>,
    pub vegetarian: Option<bool>,
    pub gluten_free: Option<bool>,
    pub dairy_free: Option<bool>,
    pub kosher: Option<bool>,
    pub halal: Option<bool>,
    pub organic: Option<bool>,
    pub non_gmo: Option<bool>,
    pub exclude_allergens: Option<String>,
    pub snap: Option<bool>,
    pub wic: Option<bool>,
    pub max_calories: Option<f64>,
    pub min_protein_g: Option<f64>,
    pub max_sugar_g: Option<f64>,
    pub max_sodium_mg: Option<f64>,
    pub nutri_score: Option<String>,
    pub max_nova: Option<i32>,
    pub pack_type: Option<String>,
    pub is_store_brand: Option<bool>,
    pub is_below_avg: Option<bool>,
    pub zip: Option<String>,
    pub radius_mi: Option<f64>,
    pub sort: Option<String>,
    pub page: Option<u32>,
    pub per_page: Option<u32>,
}

#[derive(Debug, Serialize)]
pub struct FacetSearchResponse {
    pub hits: Vec<serde_json::Value>,
    pub facet_counts: serde_json::Value,
    pub total: u64,
    pub page: u32,
    pub per_page: u32,
    pub query_time_ms: u64,
}

pub async fn facet_search(
    State(_state): State<Arc<AppState>>,
    Query(q): Query<FacetQuery>,
) -> Result<Json<FacetSearchResponse>, ApiError> {
    let typesense_url = std::env::var("TYPESENSE_URL").unwrap_or_else(|_| "http://localhost:8108".into());
    let typesense_key = std::env::var("TYPESENSE_API_KEY").unwrap_or_else(|_| "xyz".into());

    let mut filters: Vec<String> = Vec::new();

    if let Some(store) = &q.store {
        let filter = store
            .split(',')
            .filter(|s| !s.is_empty())
            .map(|c| format!("available_chains:={}", c.trim()))
            .collect::<Vec<_>>()
            .join(" || ");
        if !filter.is_empty() {
            filters.push(format!("({})", filter));
        }
    }
    if let Some(brand) = &q.brand {
        let filter = brand
            .split(',')
            .filter(|s| !s.is_empty())
            .map(|b| format!("brand:={}", b.trim()))
            .collect::<Vec<_>>()
            .join(" || ");
        if !filter.is_empty() {
            filters.push(format!("({})", filter));
        }
    }
    if let Some(cat) = &q.category { filters.push(format!("category:={}", cat)); }
    if let Some(min) = q.min_price { filters.push(format!("current_min_price_cents:>={}", min)); }
    if let Some(max) = q.max_price { filters.push(format!("current_min_price_cents:<={}", max)); }
    if q.on_sale == Some(true) { filters.push("is_on_sale:=true".into()); }
    if q.in_stock == Some(true) { filters.push("store_count:>0".into()); }
    if q.vegan == Some(true) { filters.push("vegan:=true".into()); }
    if q.vegetarian == Some(true) { filters.push("vegetarian:=true".into()); }
    if q.gluten_free == Some(true) { filters.push("gluten_free:=true".into()); }
    if q.dairy_free == Some(true) { filters.push("dairy_free:=true".into()); }
    if q.kosher == Some(true) { filters.push("kosher:=true".into()); }
    if q.halal == Some(true) { filters.push("halal:=true".into()); }
    if q.organic == Some(true) { filters.push("organic:=true".into()); }
    if q.non_gmo == Some(true) { filters.push("non_gmo:=true".into()); }
    if q.snap == Some(true) { filters.push("snap_eligible:=true".into()); }
    if q.wic == Some(true) { filters.push("wic_eligible:=true".into()); }
    if q.is_below_avg == Some(true) { filters.push("is_below_avg:=true".into()); }
    if q.is_store_brand == Some(true) { filters.push("is_store_brand:=true".into()); }

    if let Some(allergens) = &q.exclude_allergens {
        let filter = allergens
            .split(',')
            .filter(|s| !s.is_empty())
            .map(|a| format!("allergens:!={}", a.trim()))
            .collect::<Vec<_>>()
            .join(" && ");
        if !filter.is_empty() {
            filters.push(format!("({})", filter));
        }
    }

    if let Some(max_cal) = q.max_calories { filters.push(format!("calories:<={}", max_cal)); }
    if let Some(min_p) = q.min_protein_g { filters.push(format!("protein_g:>={}", min_p)); }
    if let Some(max_s) = q.max_sugar_g { filters.push(format!("sugar_g:<={}", max_s)); }
    if let Some(max_na) = q.max_sodium_mg { filters.push(format!("sodium_mg:<={}", max_na)); }
    if let Some(score) = &q.nutri_score {
        let allowed = match score.as_str() {
            "A" => "A",
            "B" => "A,B",
            "C" => "A,B,C",
            "D" => "A,B,C,D",
            _ => "A,B,C,D,E",
        };
        let filter = allowed
            .split(',')
            .map(|s| format!("nutri_score:={}", s))
            .collect::<Vec<_>>()
            .join(" || ");
        filters.push(format!("({})", filter));
    }
    if let Some(max_nova) = q.max_nova { filters.push(format!("nova_group:<={}", max_nova)); }
    if let Some(pack) = &q.pack_type { filters.push(format!("pack_type:={}", pack)); }

    let sort_by = match q.sort.as_deref() {
        Some("price_asc") => "current_min_price_cents:asc",
        Some("price_desc") => "current_min_price_cents:desc",
        Some("unit_price_asc") => "current_min_unit_price_cents:asc",
        Some("distance") => "popularity_score:desc",
        Some("discount") => "discount_percent:desc",
        Some("protein_value") => "price_per_protein_g:asc",
        Some("snap_stretcher") => "price_per_calorie:asc",
        Some("newest") => "last_price_update:desc",
        _ => "popularity_score:desc",
    };

    let facet_by = "brand,category,available_chains,nutri_score,nova_group,pack_type,vegan,vegetarian,gluten_free,dairy_free,kosher,halal,organic,snap_eligible,is_on_sale,allergens,labels";

    let filter_by = filters.join(" && ");
    let query_text = q.q.as_deref().unwrap_or("*");
    let page = q.page.unwrap_or(1);
    let per_page = q.per_page.unwrap_or(24).min(100);

    let mut params: Vec<(&str, String)> = vec![
        ("q", query_text.to_string()),
        ("query_by", "name,brand,category".to_string()),
        ("facet_by", facet_by.to_string()),
        ("max_facet_values", "50".to_string()),
        ("sort_by", sort_by.to_string()),
        ("page", page.to_string()),
        ("per_page", per_page.to_string()),
    ];
    if !filter_by.is_empty() {
        params.push(("filter_by", filter_by));
    }

    let client = reqwest::Client::new();
    let response = client
        .get(format!("{}/collections/products/documents/search", typesense_url))
        .header("X-TYPESENSE-API-KEY", &typesense_key)
        .query(&params)
        .send()
        .await
        .map_err(|e| ApiError::Internal(anyhow::anyhow!("typesense error: {}", e)))?;

    if !response.status().is_success() {
        return Err(ApiError::Internal(anyhow::anyhow!(
            "typesense returned {}",
            response.status()
        )));
    }

    let data: serde_json::Value = response
        .json()
        .await
        .map_err(|e| ApiError::Internal(anyhow::anyhow!(e)))?;

    Ok(Json(FacetSearchResponse {
        hits: data["hits"].as_array().cloned().unwrap_or_default(),
        facet_counts: data["facet_counts"].clone(),
        total: data["found"].as_u64().unwrap_or(0),
        page,
        per_page,
        query_time_ms: data["search_time_ms"].as_u64().unwrap_or(0),
    }))
}
