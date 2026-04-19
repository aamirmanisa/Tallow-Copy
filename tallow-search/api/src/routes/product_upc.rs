use axum::{Router, routing::get, Json, extract::Path};
use axum::http::StatusCode;
use serde::Serialize;

use crate::state::AppState;

#[derive(Serialize)]
pub struct UpcProduct {
    pub barcode: String,
    pub name: Option<String>,
    pub brand: Option<String>,
    pub categories: Option<String>,
    pub image_url: Option<String>,
    pub ingredients: Option<String>,
    pub nutrition: Option<serde_json::Value>,
    pub quantity: Option<String>,
    pub nutriscore: Option<String>,
    pub nova_group: Option<i64>,
}

pub fn routes() -> Router<AppState> {
    Router::new().route("/api/v1/product/upc/{barcode}", get(product_by_upc))
}

/// GET /api/v1/product/upc/{barcode}
///
/// Proxies to Open Food Facts API and returns product info
/// including nutrition, ingredients, images, brand, and categories.
async fn product_by_upc(
    Path(barcode): Path<String>,
) -> Result<Json<UpcProduct>, (StatusCode, Json<serde_json::Value>)> {
    // Validate barcode: 8-14 digits
    if barcode.len() < 8 || barcode.len() > 14 || !barcode.chars().all(|c| c.is_ascii_digit()) {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "barcode must be 8-14 digits"})),
        ));
    }

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .unwrap();

    let url = format!(
        "https://world.openfoodfacts.org/api/v2/product/{}.json",
        barcode
    );

    let resp = client
        .get(&url)
        .header("User-Agent", "TallowSearch/1.0 (contact@tallow-lang.org)")
        .send()
        .await
        .map_err(|e| {
            tracing::error!("Open Food Facts request failed: {}", e);
            (
                StatusCode::BAD_GATEWAY,
                Json(serde_json::json!({"error": "upstream Open Food Facts API unavailable"})),
            )
        })?;

    let body: serde_json::Value = resp.json().await.map_err(|e| {
        tracing::error!("Open Food Facts parse failed: {}", e);
        (
            StatusCode::BAD_GATEWAY,
            Json(serde_json::json!({"error": "failed to parse upstream response"})),
        )
    })?;

    let status = body["status"].as_i64().unwrap_or(0);
    if status != 1 {
        return Err((
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error": "product not found", "barcode": barcode})),
        ));
    }

    let product = &body["product"];

    // Build nutrition summary from nutriments
    let nutrition = if product["nutriments"].is_object() {
        let n = &product["nutriments"];
        Some(serde_json::json!({
            "energy_kcal_100g": n["energy-kcal_100g"],
            "fat_100g": n["fat_100g"],
            "saturated_fat_100g": n["saturated-fat_100g"],
            "carbohydrates_100g": n["carbohydrates_100g"],
            "sugars_100g": n["sugars_100g"],
            "fiber_100g": n["fiber_100g"],
            "proteins_100g": n["proteins_100g"],
            "salt_100g": n["salt_100g"],
            "sodium_100g": n["sodium_100g"],
            "serving_size": product["serving_size"],
        }))
    } else {
        None
    };

    Ok(Json(UpcProduct {
        barcode: barcode.clone(),
        name: product["product_name"].as_str().map(String::from),
        brand: product["brands"].as_str().map(String::from),
        categories: product["categories"].as_str().map(String::from),
        image_url: product["image_front_url"].as_str().map(String::from),
        ingredients: product["ingredients_text"].as_str().map(String::from),
        nutrition,
        quantity: product["quantity"].as_str().map(String::from),
        nutriscore: product["nutriscore_grade"].as_str().map(String::from),
        nova_group: product["nova_group"].as_i64(),
    }))
}
