use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Product {
    pub id: String,
    pub name: String,
    pub brand: Option<String>,
    pub category: Option<String>,
    pub upc: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ProductSearchResult {
    pub id: String,
    pub name: String,
    pub score: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Price {
    pub product_id: String,
    pub store_id: String,
    pub price_cents: i64,
    pub currency: String,
    pub observed_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PriceHistoryPoint {
    pub date: DateTime<Utc>,
    pub price_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Ingredient {
    pub name: String,
    pub quantity: f64,
    pub unit: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Recipe {
    pub name: String,
    pub ingredients: Vec<Ingredient>,
    pub zip: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct BasketItem {
    pub product_id: String,
    pub name: String,
    pub price_cents: i64,
    pub quantity: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct OptimizedBasket {
    pub total_cents: i64,
    pub currency: String,
    pub store_id: String,
    pub items: Vec<BasketItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Store {
    pub id: String,
    pub name: String,
    pub zip: String,
    pub distance_miles: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Watchlist {
    pub id: String,
    pub user: String,
    pub product_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Alert {
    pub id: String,
    pub user: String,
    pub product_id: String,
    pub threshold_cents: i64,
}
