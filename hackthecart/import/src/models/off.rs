//! Open Food Facts DTOs.

use serde::Deserialize;
use std::collections::HashMap;

/// Subset of fields from the OFF JSONL dump.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct OffProductRaw {
    #[serde(default)]
    pub code: String,
    #[serde(default)]
    pub product_name: Option<String>,
    #[serde(default)]
    pub brands: Option<String>,
    #[serde(default)]
    pub categories: Option<String>,
    #[serde(default)]
    pub quantity: Option<String>,
    #[serde(default)]
    pub countries_tags: Vec<String>,
    #[serde(default)]
    pub image_url: Option<String>,
    #[serde(default)]
    pub ingredients_text: Option<String>,
    #[serde(default)]
    pub allergens: Option<String>,
    #[serde(default)]
    pub nutriscore_grade: Option<String>,
    #[serde(default)]
    pub nova_group: Option<serde_json::Value>,
    #[serde(default)]
    pub nutriments: HashMap<String, serde_json::Value>,
}

#[derive(Debug, Clone)]
pub struct OffProduct {
    pub code: String,
    pub product_name: Option<String>,
    pub brands: Option<String>,
    pub categories: Option<String>,
    pub quantity: Option<String>,
    pub countries_tags: Vec<String>,
    pub image_url: Option<String>,
    pub ingredients_text: Option<String>,
    pub allergens: Option<String>,
    pub nutriscore_grade: Option<String>,
    pub nova_group: Option<i32>,
    pub nutriments: HashMap<String, f64>,
}

impl From<OffProductRaw> for OffProduct {
    fn from(r: OffProductRaw) -> Self {
        let nova_group = r.nova_group.as_ref().and_then(|v| {
            v.as_i64().map(|n| n as i32).or_else(|| v.as_str().and_then(|s| s.parse().ok()))
        });
        let nutriments = r
            .nutriments
            .into_iter()
            .filter_map(|(k, v)| {
                let f = v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))?;
                Some((k, f))
            })
            .collect();
        OffProduct {
            code: r.code,
            product_name: r.product_name,
            brands: r.brands,
            categories: r.categories,
            quantity: r.quantity,
            countries_tags: r.countries_tags,
            image_url: r.image_url,
            ingredients_text: r.ingredients_text,
            allergens: r.allergens,
            nutriscore_grade: r.nutriscore_grade,
            nova_group,
            nutriments,
        }
    }
}
