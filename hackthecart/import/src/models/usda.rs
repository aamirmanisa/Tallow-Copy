//! USDA FoodData Central DTOs.

use serde::Deserialize;

/// Row from `branded_food.csv`.
#[derive(Debug, Clone, Deserialize)]
pub struct UsdaBrandedFoodCsv {
    pub fdc_id: i64,
    #[serde(default)]
    pub brand_owner: String,
    #[serde(default)]
    pub brand_name: String,
    #[serde(default)]
    pub subbrand_name: String,
    #[serde(default)]
    pub gtin_upc: String,
    #[serde(default)]
    pub ingredients: String,
    #[serde(default)]
    pub serving_size: String,
    #[serde(default)]
    pub serving_size_unit: String,
    #[serde(default)]
    pub household_serving_fulltext: String,
    #[serde(default)]
    pub branded_food_category: String,
    #[serde(default)]
    pub data_source: String,
    #[serde(default)]
    pub modified_date: String,
}

/// Cleaned representation matching the public spec.
#[derive(Debug, Clone)]
pub struct UsdaBrandedFood {
    pub fdc_id: i64,
    pub brand_owner: String,
    pub brand_name: String,
    pub subbrand_name: Option<String>,
    pub gtin_upc: Option<String>,
    pub ingredients: Option<String>,
    pub serving_size: Option<f64>,
    pub serving_size_unit: Option<String>,
    pub household_serving: Option<String>,
    pub branded_food_category: Option<String>,
    pub data_source: String,
    pub modified_date: Option<String>,
}

fn opt(s: String) -> Option<String> {
    let t = s.trim();
    if t.is_empty() {
        None
    } else {
        Some(t.to_string())
    }
}

impl From<UsdaBrandedFoodCsv> for UsdaBrandedFood {
    fn from(r: UsdaBrandedFoodCsv) -> Self {
        let serving_size = r.serving_size.trim().parse::<f64>().ok();
        UsdaBrandedFood {
            fdc_id: r.fdc_id,
            brand_owner: r.brand_owner.trim().to_string(),
            brand_name: r.brand_name.trim().to_string(),
            subbrand_name: opt(r.subbrand_name),
            gtin_upc: opt(r.gtin_upc).map(|s| s.trim_start_matches('0').to_string()).filter(|s| !s.is_empty()),
            ingredients: opt(r.ingredients),
            serving_size,
            serving_size_unit: opt(r.serving_size_unit),
            household_serving: opt(r.household_serving_fulltext),
            branded_food_category: opt(r.branded_food_category),
            data_source: r.data_source,
            modified_date: opt(r.modified_date),
        }
    }
}
