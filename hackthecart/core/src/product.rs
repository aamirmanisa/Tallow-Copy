use crate::ids::*;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Product {
    pub id: ProductId,
    pub upc: Option<String>,
    pub gtin: Option<String>,
    pub asin: Option<String>,
    pub name: String,
    pub brand: Option<String>,
    pub manufacturer: Option<String>,
    pub category: Option<String>,
    pub size_value: Option<f64>,
    pub size_unit: Option<String>,
    pub pack_count: Option<i32>,
    pub image_url: Option<String>,
    pub description: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Store {
    pub id: StoreId,
    pub chain: Option<String>,
    pub banner: Option<String>,
    pub name: String,
    pub address: Option<String>,
    pub city: Option<String>,
    pub state: Option<String>,
    pub zip: Option<Zip>,
    pub lat: f64,
    pub lng: f64,
    pub distance_miles: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PriceObservation {
    pub product_id: ProductId,
    pub store_id: StoreId,
    pub observed_at: DateTime<Utc>,
    pub price_cents: Cents,
    pub sale_price_cents: Option<Cents>,
    pub unit_price_cents: Option<Cents>,
    pub unit: Option<String>,
    pub in_stock: bool,
    pub source: String,
    pub confidence: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Brand {
    pub id: BrandId,
    pub name: String,
    pub logo_url: Option<String>,
    pub parent_company: Option<String>,
}
