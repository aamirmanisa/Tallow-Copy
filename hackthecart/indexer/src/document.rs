use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductDocument {
    pub equivalence_group_id: String,
    pub name: String,
    pub name_es: Option<String>,
    pub category_path: String,
    pub brand_tags: Vec<String>,
    pub dietary_tags: Vec<String>,
    pub allergens: Vec<String>,
    pub synonyms: Vec<String>,
    pub min_price_cents: i64,
    pub max_price_cents: i64,
    pub price_per_unit_cents: Option<i64>,
    pub price_per_g_protein_cents: Option<i64>,
    pub snap_eligible: bool,
    pub on_sale_stores: Vec<String>,
    pub freshness_tier: String,
    pub trending_delta_7d: f64,
    pub popularity_score: f64,
    pub last_updated_unix: i64,
    pub image_url: Option<String>,
    pub store_breakdown: Vec<StoreEntry>,
    pub _geo: Option<GeoPoint>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoreEntry {
    pub store_id: String,
    pub store_name: String,
    pub price_cents: i64,
    pub on_sale: bool,
    pub last_seen_unix: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeoPoint {
    pub lat: f64,
    pub lng: f64,
}

impl ProductDocument {
    pub fn stub(id: &str) -> Self {
        Self {
            equivalence_group_id: id.into(),
            name: "stub".into(),
            name_es: None,
            category_path: "stub".into(),
            brand_tags: vec![],
            dietary_tags: vec![],
            allergens: vec![],
            synonyms: vec![],
            min_price_cents: 0,
            max_price_cents: 0,
            price_per_unit_cents: None,
            price_per_g_protein_cents: None,
            snap_eligible: false,
            on_sale_stores: vec![],
            freshness_tier: "shelf_stable".into(),
            trending_delta_7d: 0.0,
            popularity_score: 0.0,
            last_updated_unix: 0,
            image_url: None,
            store_breakdown: vec![],
            _geo: None,
        }
    }
}
