//! Nutrition + ingredients endpoint for HackTheCart products.

use axum::{
    extract::{Path, State},
    response::Json,
    routing::get,
    Router,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::error::ApiError;
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/v1/products/{id}/nutrition", get(get_nutrition))
        .route("/api/v1/products/{id}/ingredients", get(get_ingredients))
}

#[derive(Debug, Serialize, Deserialize)]
pub struct NutritionResponse {
    pub product_id: i64,
    pub serving_size: Option<ServingSize>,
    pub macros: Macros,
    pub vitamins: Vitamins,
    pub minerals: Minerals,
    pub classifications: Classifications,
    pub source: String,
    pub last_updated: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ServingSize {
    pub value: Option<f64>,
    pub unit: Option<String>,
    pub text: Option<String>,
    pub servings_per_container: Option<f64>,
}

#[derive(Debug, Serialize, Deserialize, Default)]
pub struct Macros {
    pub calories: Option<f64>,
    pub total_fat_g: Option<f64>,
    pub saturated_fat_g: Option<f64>,
    pub trans_fat_g: Option<f64>,
    pub cholesterol_mg: Option<f64>,
    pub sodium_mg: Option<f64>,
    pub total_carbs_g: Option<f64>,
    pub fiber_g: Option<f64>,
    pub sugar_g: Option<f64>,
    pub added_sugar_g: Option<f64>,
    pub protein_g: Option<f64>,
}

#[derive(Debug, Serialize, Deserialize, Default)]
pub struct Vitamins {
    pub vitamin_a_rae_mcg: Option<f64>,
    pub vitamin_c_mg: Option<f64>,
    pub vitamin_d_mcg: Option<f64>,
    pub vitamin_e_mg: Option<f64>,
    pub vitamin_k_mcg: Option<f64>,
    pub thiamine_mg: Option<f64>,
    pub riboflavin_mg: Option<f64>,
    pub niacin_mg: Option<f64>,
    pub vitamin_b6_mg: Option<f64>,
    pub folate_mcg: Option<f64>,
    pub vitamin_b12_mcg: Option<f64>,
}

#[derive(Debug, Serialize, Deserialize, Default)]
pub struct Minerals {
    pub calcium_mg: Option<f64>,
    pub iron_mg: Option<f64>,
    pub magnesium_mg: Option<f64>,
    pub phosphorus_mg: Option<f64>,
    pub potassium_mg: Option<f64>,
    pub zinc_mg: Option<f64>,
}

#[derive(Debug, Serialize, Deserialize, Default)]
pub struct Classifications {
    pub nutri_score: Option<String>,
    pub nova_group: Option<i32>,
    pub eco_score: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct IngredientsResponse {
    pub product_id: i64,
    pub ingredients_text: Option<String>,
    pub ingredients_list: Vec<String>,
    pub ingredients_count: Option<i32>,
    pub allergens: Vec<String>,
    pub traces: Vec<String>,
    pub dietary: DietaryFlags,
    pub labels: Vec<String>,
    pub additives: Vec<String>,
    pub palm_oil: Option<bool>,
    pub palm_oil_sustainable: Option<bool>,
    pub source: String,
    pub last_updated: String,
}

#[derive(Debug, Serialize, Deserialize, Default)]
pub struct DietaryFlags {
    pub vegan: Option<bool>,
    pub vegetarian: Option<bool>,
    pub gluten_free: Option<bool>,
    pub dairy_free: Option<bool>,
    pub kosher: Option<bool>,
    pub halal: Option<bool>,
    pub organic: Option<bool>,
    pub non_gmo: Option<bool>,
}

pub async fn get_nutrition(
    Path(product_id): Path<i64>,
    State(state): State<Arc<AppState>>,
) -> Result<Json<NutritionResponse>, ApiError> {
    let pool = state.pool.as_ref().ok_or_else(|| {
        ApiError::Internal(anyhow::anyhow!("database not connected"))
    })?;

    let row = sqlx::query_as::<_, NutritionRow>(
        r#"SELECT canonical_product_id, serving_size_value, serving_size_unit, serving_size_text,
                  servings_per_container, calories, total_fat_g, saturated_fat_g, trans_fat_g,
                  cholesterol_mg, sodium_mg, total_carbs_g, fiber_g, sugar_g, added_sugar_g, protein_g,
                  vitamin_a_rae_mcg, vitamin_c_mg, vitamin_d_mcg, vitamin_e_mg, vitamin_k_mcg,
                  thiamine_mg, riboflavin_mg, niacin_mg, vitamin_b6_mg, folate_mcg, vitamin_b12_mcg,
                  calcium_mg, iron_mg, magnesium_mg, phosphorus_mg, potassium_mg, zinc_mg,
                  nutri_score, nova_group, eco_score, source, last_updated
           FROM product_nutrition WHERE canonical_product_id = $1"#,
    )
    .bind(product_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| ApiError::Internal(e.into()))?;

    let row = row.ok_or_else(|| ApiError::NotFound("product not found".to_string()))?;
    Ok(Json(row.into()))
}

pub async fn get_ingredients(
    Path(product_id): Path<i64>,
    State(state): State<Arc<AppState>>,
) -> Result<Json<IngredientsResponse>, ApiError> {
    let pool = state.pool.as_ref().ok_or_else(|| {
        ApiError::Internal(anyhow::anyhow!("database not connected"))
    })?;

    let row = sqlx::query_as::<_, IngredientsRow>(
        r#"SELECT canonical_product_id, ingredients_text, ingredients_list, ingredients_count,
                  allergens, traces, vegan, vegetarian, gluten_free, dairy_free, kosher, halal,
                  organic, non_gmo, labels, additives, palm_oil, palm_oil_sustainable, source, last_updated
           FROM product_ingredients WHERE canonical_product_id = $1"#,
    )
    .bind(product_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| ApiError::Internal(e.into()))?;

    let row = row.ok_or_else(|| ApiError::NotFound("product not found".to_string()))?;
    Ok(Json(row.into()))
}

#[derive(sqlx::FromRow)]
struct NutritionRow {
    canonical_product_id: i64,
    serving_size_value: Option<f64>,
    serving_size_unit: Option<String>,
    serving_size_text: Option<String>,
    servings_per_container: Option<f64>,
    calories: Option<f64>,
    total_fat_g: Option<f64>,
    saturated_fat_g: Option<f64>,
    trans_fat_g: Option<f64>,
    cholesterol_mg: Option<f64>,
    sodium_mg: Option<f64>,
    total_carbs_g: Option<f64>,
    fiber_g: Option<f64>,
    sugar_g: Option<f64>,
    added_sugar_g: Option<f64>,
    protein_g: Option<f64>,
    vitamin_a_rae_mcg: Option<f64>,
    vitamin_c_mg: Option<f64>,
    vitamin_d_mcg: Option<f64>,
    vitamin_e_mg: Option<f64>,
    vitamin_k_mcg: Option<f64>,
    thiamine_mg: Option<f64>,
    riboflavin_mg: Option<f64>,
    niacin_mg: Option<f64>,
    vitamin_b6_mg: Option<f64>,
    folate_mcg: Option<f64>,
    vitamin_b12_mcg: Option<f64>,
    calcium_mg: Option<f64>,
    iron_mg: Option<f64>,
    magnesium_mg: Option<f64>,
    phosphorus_mg: Option<f64>,
    potassium_mg: Option<f64>,
    zinc_mg: Option<f64>,
    nutri_score: Option<String>,
    nova_group: Option<i32>,
    eco_score: Option<String>,
    source: String,
    last_updated: chrono::DateTime<chrono::Utc>,
}

impl From<NutritionRow> for NutritionResponse {
    fn from(r: NutritionRow) -> Self {
        Self {
            product_id: r.canonical_product_id,
            serving_size: Some(ServingSize {
                value: r.serving_size_value,
                unit: r.serving_size_unit,
                text: r.serving_size_text,
                servings_per_container: r.servings_per_container,
            }),
            macros: Macros {
                calories: r.calories,
                total_fat_g: r.total_fat_g,
                saturated_fat_g: r.saturated_fat_g,
                trans_fat_g: r.trans_fat_g,
                cholesterol_mg: r.cholesterol_mg,
                sodium_mg: r.sodium_mg,
                total_carbs_g: r.total_carbs_g,
                fiber_g: r.fiber_g,
                sugar_g: r.sugar_g,
                added_sugar_g: r.added_sugar_g,
                protein_g: r.protein_g,
            },
            vitamins: Vitamins {
                vitamin_a_rae_mcg: r.vitamin_a_rae_mcg,
                vitamin_c_mg: r.vitamin_c_mg,
                vitamin_d_mcg: r.vitamin_d_mcg,
                vitamin_e_mg: r.vitamin_e_mg,
                vitamin_k_mcg: r.vitamin_k_mcg,
                thiamine_mg: r.thiamine_mg,
                riboflavin_mg: r.riboflavin_mg,
                niacin_mg: r.niacin_mg,
                vitamin_b6_mg: r.vitamin_b6_mg,
                folate_mcg: r.folate_mcg,
                vitamin_b12_mcg: r.vitamin_b12_mcg,
            },
            minerals: Minerals {
                calcium_mg: r.calcium_mg,
                iron_mg: r.iron_mg,
                magnesium_mg: r.magnesium_mg,
                phosphorus_mg: r.phosphorus_mg,
                potassium_mg: r.potassium_mg,
                zinc_mg: r.zinc_mg,
            },
            classifications: Classifications {
                nutri_score: r.nutri_score,
                nova_group: r.nova_group,
                eco_score: r.eco_score,
            },
            source: r.source,
            last_updated: r.last_updated.to_rfc3339(),
        }
    }
}

#[derive(sqlx::FromRow)]
struct IngredientsRow {
    canonical_product_id: i64,
    ingredients_text: Option<String>,
    ingredients_list: Vec<String>,
    ingredients_count: Option<i32>,
    allergens: Vec<String>,
    traces: Vec<String>,
    vegan: Option<bool>,
    vegetarian: Option<bool>,
    gluten_free: Option<bool>,
    dairy_free: Option<bool>,
    kosher: Option<bool>,
    halal: Option<bool>,
    organic: Option<bool>,
    non_gmo: Option<bool>,
    labels: Vec<String>,
    additives: Vec<String>,
    palm_oil: Option<bool>,
    palm_oil_sustainable: Option<bool>,
    source: String,
    last_updated: chrono::DateTime<chrono::Utc>,
}

impl From<IngredientsRow> for IngredientsResponse {
    fn from(r: IngredientsRow) -> Self {
        Self {
            product_id: r.canonical_product_id,
            ingredients_text: r.ingredients_text,
            ingredients_list: r.ingredients_list,
            ingredients_count: r.ingredients_count,
            allergens: r.allergens,
            traces: r.traces,
            dietary: DietaryFlags {
                vegan: r.vegan,
                vegetarian: r.vegetarian,
                gluten_free: r.gluten_free,
                dairy_free: r.dairy_free,
                kosher: r.kosher,
                halal: r.halal,
                organic: r.organic,
                non_gmo: r.non_gmo,
            },
            labels: r.labels,
            additives: r.additives,
            palm_oil: r.palm_oil,
            palm_oil_sustainable: r.palm_oil_sustainable,
            source: r.source,
            last_updated: r.last_updated.to_rfc3339(),
        }
    }
}
