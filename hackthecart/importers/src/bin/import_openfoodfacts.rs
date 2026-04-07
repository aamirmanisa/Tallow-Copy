//! Import Open Food Facts JSONL dump (gzipped) into canonical_products,
//! product_nutrition, and product_ingredients.
//!
//! Download:
//!   https://static.openfoodfacts.org/data/openfoodfacts-products.jsonl.gz
//!
//! Filters records whose `countries_tags` contains `en:united-states`.
//! Merges with existing USDA records on UPC match using source priority.
//! USDA is considered higher priority for nutrition — OFF rows only
//! overwrite existing nutrition/ingredients rows when the existing row is
//! from `open_food_facts` (or confidence is lower).

use anyhow::{Context, Result};
use clap::Parser;
use flate2::read::GzDecoder;
use hackthecart_importers::sources::SOURCE_PRIORITY;
use hackthecart_importers::{
    canonical_id, merge_product, normalize_brand, parse_size, CanonicalProduct, Database,
};
use indicatif::{ProgressBar, ProgressStyle};
use serde::Deserialize;
use std::fs::File;
use std::io::{BufRead, BufReader};

#[derive(Parser, Debug)]
struct Args {
    /// Path to openfoodfacts-products.jsonl.gz
    #[arg(long)]
    gz: String,
    #[arg(long, default_value = "postgres://localhost/hackthecart")]
    db: String,
    #[arg(long, default_value_t = false)]
    dry_run: bool,
}

#[derive(Debug, Deserialize, Default)]
struct OffRecord {
    #[serde(default)]
    code: String,
    #[serde(default)]
    product_name: String,
    #[serde(default)]
    product_name_en: String,
    #[serde(default)]
    brands: String,
    #[serde(default)]
    quantity: String,
    #[serde(default)]
    serving_size: String,
    #[serde(default)]
    serving_quantity: Option<f64>,
    #[serde(default)]
    categories: String,
    #[serde(default)]
    image_url: String,
    #[serde(default)]
    nutrition_grade_fr: String,
    #[serde(default)]
    nutriscore_grade: String,
    #[serde(default)]
    nutriscore_score: Option<f64>,
    #[serde(default)]
    nova_group: Option<i32>,
    #[serde(default)]
    ecoscore_grade: String,
    #[serde(default)]
    countries_tags: Vec<String>,

    #[serde(default)]
    ingredients_text: String,
    #[serde(default)]
    ingredients_text_en: String,
    #[serde(default)]
    ingredients_tags: Vec<String>,
    #[serde(default)]
    ingredients_n: Option<i32>,

    #[serde(default)]
    allergens_tags: Vec<String>,
    #[serde(default)]
    traces_tags: Vec<String>,

    #[serde(default)]
    labels_tags: Vec<String>,

    #[serde(default)]
    additives_tags: Vec<String>,
    #[serde(default)]
    ingredients_from_palm_oil_n: Option<i32>,

    #[serde(default)]
    nutriments: serde_json::Value,
}

// ---- helpers -------------------------------------------------------------

fn nutriment(nutriments: &serde_json::Value, key: &str) -> Option<f64> {
    nutriments.get(key).and_then(|v| v.as_f64())
}

/// Prefer `_serving` value, fall back to `_100g` scaled by serving_quantity/100.
fn nutri_serving(nutriments: &serde_json::Value, base: &str, serving_g: Option<f64>) -> Option<f64> {
    if let Some(v) = nutriment(nutriments, &format!("{base}_serving")) {
        return Some(v);
    }
    let per_100 = nutriment(nutriments, &format!("{base}_100g"))?;
    let g = serving_g?;
    if g <= 0.0 {
        return None;
    }
    Some(per_100 * g / 100.0)
}

fn off_tag(tag: &str) -> String {
    let stripped = tag.strip_prefix("en:").unwrap_or(tag);
    let s = stripped.replace('-', "_");
    // Normalize OFF's "tree-nuts" → "tree_nut" (singular FDA form)
    match s.as_str() {
        "tree_nuts" => "tree_nut".to_string(),
        "nuts" => "tree_nut".to_string(),
        "peanuts" => "peanut".to_string(),
        "eggs" => "egg".to_string(),
        _ => s,
    }
}

fn off_tags(arr: &[String]) -> Vec<String> {
    arr.iter().map(|s| off_tag(s)).collect()
}

fn nutri_score(grade: &str) -> Option<String> {
    grade
        .chars()
        .next()
        .map(|c| c.to_ascii_uppercase())
        .filter(|c| matches!(c, 'A'..='E'))
        .map(|c| c.to_string())
}

fn has_tag(tags: &[String], target: &str) -> bool {
    tags.iter().any(|t| t == target)
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();

    let db = if args.dry_run {
        None
    } else {
        Some(Database::connect(&args.db).await.context("db connect")?)
    };

    let f = File::open(&args.gz).with_context(|| format!("open {}", args.gz))?;
    let gz = GzDecoder::new(f);
    let reader = BufReader::new(gz);

    let pb = ProgressBar::new_spinner();
    pb.set_style(ProgressStyle::with_template("{spinner} {pos} records · {elapsed}").unwrap());

    let mut imported = 0u64;
    let mut skipped = 0u64;

    for line in reader.lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => {
                skipped += 1;
                continue;
            }
        };
        if line.trim().is_empty() {
            continue;
        }
        let rec: OffRecord = match serde_json::from_str(&line) {
            Ok(r) => r,
            Err(_) => {
                skipped += 1;
                continue;
            }
        };

        if !rec.countries_tags.iter().any(|c| c == "en:united-states") {
            continue;
        }

        let product_name = if !rec.product_name_en.is_empty() {
            rec.product_name_en.clone()
        } else {
            rec.product_name.clone()
        };
        if product_name.is_empty() || rec.brands.is_empty() {
            skipped += 1;
            continue;
        }

        let (size_value, size_unit) = parse_size(&rec.quantity)
            .map(|(v, u)| (Some(v), Some(u)))
            .unwrap_or((None, None));

        let id = canonical_id(
            &rec.brands,
            &product_name,
            size_value.unwrap_or(0.0),
            size_unit.as_deref().unwrap_or(""),
        );

        let category = rec.categories.split(',').next().map(|s| s.trim().to_string());
        let category = category.filter(|s| !s.is_empty());

        let incoming = CanonicalProduct {
            id: id.clone(),
            upc: if rec.code.is_empty() { None } else { Some(rec.code.clone()) },
            brand: normalize_brand(&rec.brands),
            name: product_name.clone(),
            size_value,
            size_unit,
            category,
            image_url: if rec.image_url.is_empty() { None } else { Some(rec.image_url.clone()) },
            source: "open_food_facts".to_string(),
            trust_score: 0.85,
            extra: serde_json::json!({
                "nutrition_grade": rec.nutrition_grade_fr,
                "nutriscore_grade": rec.nutriscore_grade,
                "ecoscore_grade": rec.ecoscore_grade,
                "nova_group": rec.nova_group,
            }),
        };

        if let Some(db) = &db {
            if let Some(db_id) = upsert_with_merge(db, &incoming).await? {
                upsert_nutrition(db, db_id, &rec).await?;
                upsert_ingredients(db, db_id, &rec).await?;
            }
        }

        imported += 1;
        if imported % 1000 == 0 {
            pb.set_position(imported);
        }
    }

    pb.finish_with_message(format!("done — {imported} imported, {skipped} skipped"));
    Ok(())
}

async fn upsert_with_merge(db: &Database, incoming: &CanonicalProduct) -> Result<Option<i64>> {
    // Try fetch by UPC first, fall back to id.
    let existing: Option<(String, String, String, Option<f64>, Option<String>, Option<String>, Option<String>, String, f64, serde_json::Value)> =
        if let Some(upc) = &incoming.upc {
            sqlx::query_as(
                "SELECT id, brand, name, size_value, size_unit, category, image_url, source, trust_score, extra
                 FROM canonical_products WHERE upc = $1 LIMIT 1",
            )
            .bind(upc)
            .fetch_optional(&db.pool)
            .await?
        } else {
            sqlx::query_as(
                "SELECT id, brand, name, size_value, size_unit, category, image_url, source, trust_score, extra
                 FROM canonical_products WHERE id = $1 LIMIT 1",
            )
            .bind(&incoming.id)
            .fetch_optional(&db.pool)
            .await?
        };

    let merged = match existing {
        Some(row) => {
            let existing_p = CanonicalProduct {
                id: row.0,
                upc: incoming.upc.clone(),
                brand: row.1,
                name: row.2,
                size_value: row.3,
                size_unit: row.4,
                category: row.5,
                image_url: row.6,
                source: row.7,
                trust_score: row.8,
                extra: row.9,
            };
            merge_product(&existing_p, incoming, SOURCE_PRIORITY)
        }
        None => incoming.clone(),
    };

    let row: Option<(i64,)> = sqlx::query_as(
        r#"
        INSERT INTO canonical_products
            (id, upc, brand, name, size_value, size_unit, category, image_url, source, trust_score, extra)
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)
        ON CONFLICT (id) DO UPDATE SET
            upc        = EXCLUDED.upc,
            brand      = EXCLUDED.brand,
            name       = EXCLUDED.name,
            size_value = EXCLUDED.size_value,
            size_unit  = EXCLUDED.size_unit,
            category   = EXCLUDED.category,
            image_url  = EXCLUDED.image_url,
            source     = EXCLUDED.source,
            trust_score= EXCLUDED.trust_score,
            extra      = EXCLUDED.extra
        RETURNING id
        "#,
    )
    .bind(&merged.id)
    .bind(&merged.upc)
    .bind(&merged.brand)
    .bind(&merged.name)
    .bind(merged.size_value)
    .bind(&merged.size_unit)
    .bind(&merged.category)
    .bind(&merged.image_url)
    .bind(&merged.source)
    .bind(merged.trust_score)
    .bind(&merged.extra)
    .fetch_optional(&db.pool)
    .await?;

    Ok(row.map(|r| r.0))
}

async fn upsert_nutrition(db: &Database, product_id: i64, rec: &OffRecord) -> Result<()> {
    let n = &rec.nutriments;
    let serving_g = rec.serving_quantity;

    let calories = nutri_serving(n, "energy-kcal", serving_g);
    let protein_g = nutri_serving(n, "proteins", serving_g);
    let total_carbs_g = nutri_serving(n, "carbohydrates", serving_g);
    let sugar_g = nutri_serving(n, "sugars", serving_g);
    let fiber_g = nutri_serving(n, "fiber", serving_g);
    let total_fat_g = nutri_serving(n, "fat", serving_g);
    let saturated_fat_g = nutri_serving(n, "saturated-fat", serving_g);
    let trans_fat_g = nutri_serving(n, "trans-fat", serving_g);
    let cholesterol_g = nutri_serving(n, "cholesterol", serving_g);
    let cholesterol_mg = cholesterol_g.map(|g| g * 1000.0);

    // OFF reports these in grams per serving — convert to mg/mcg.
    let sodium_mg = nutri_serving(n, "sodium", serving_g).map(|g| g * 1000.0);
    let calcium_mg = nutri_serving(n, "calcium", serving_g).map(|g| g * 1000.0);
    let iron_mg = nutri_serving(n, "iron", serving_g).map(|g| g * 1000.0);
    let magnesium_mg = nutri_serving(n, "magnesium", serving_g).map(|g| g * 1000.0);
    let potassium_mg = nutri_serving(n, "potassium", serving_g).map(|g| g * 1000.0);
    let zinc_mg = nutri_serving(n, "zinc", serving_g).map(|g| g * 1000.0);
    let phosphorus_mg = nutri_serving(n, "phosphorus", serving_g).map(|g| g * 1000.0);

    let vitamin_c_mg = nutri_serving(n, "vitamin-c", serving_g).map(|g| g * 1000.0);
    let vitamin_a_rae_mcg =
        nutri_serving(n, "vitamin-a", serving_g).map(|g| g * 1_000_000.0);
    let vitamin_d_mcg = nutri_serving(n, "vitamin-d", serving_g).map(|g| g * 1_000_000.0);
    let vitamin_e_mg = nutri_serving(n, "vitamin-e", serving_g).map(|g| g * 1000.0);
    let vitamin_k_mcg = nutri_serving(n, "vitamin-k", serving_g).map(|g| g * 1_000_000.0);
    let vitamin_b6_mg = nutri_serving(n, "vitamin-b6", serving_g).map(|g| g * 1000.0);
    let vitamin_b12_mcg =
        nutri_serving(n, "vitamin-b12", serving_g).map(|g| g * 1_000_000.0);

    let nutri = nutri_score(&rec.nutriscore_grade);
    let eco = nutri_score(&rec.ecoscore_grade);

    let serving_size_text = if rec.serving_size.is_empty() {
        None
    } else {
        Some(rec.serving_size.clone())
    };

    sqlx::query(
        r#"
        INSERT INTO product_nutrition (
            canonical_product_id,
            serving_size_value, serving_size_unit, serving_size_text,
            calories,
            total_fat_g, saturated_fat_g, trans_fat_g,
            cholesterol_mg, sodium_mg,
            total_carbs_g, fiber_g, sugar_g, protein_g,
            vitamin_a_rae_mcg, vitamin_c_mg, vitamin_d_mcg, vitamin_e_mg, vitamin_k_mcg,
            vitamin_b6_mg, vitamin_b12_mcg,
            calcium_mg, iron_mg, magnesium_mg, phosphorus_mg, potassium_mg, zinc_mg,
            nutri_score, nutri_score_value, nova_group, eco_score,
            source, source_id, confidence
        ) VALUES (
            $1,
            $2, $3, $4,
            $5,
            $6, $7, $8,
            $9, $10,
            $11, $12, $13, $14,
            $15, $16, $17, $18, $19,
            $20, $21,
            $22, $23, $24, $25, $26, $27,
            $28, $29, $30, $31,
            $32, $33, $34
        )
        ON CONFLICT (canonical_product_id) DO UPDATE SET
            serving_size_value = EXCLUDED.serving_size_value,
            serving_size_unit  = EXCLUDED.serving_size_unit,
            serving_size_text  = EXCLUDED.serving_size_text,
            calories           = EXCLUDED.calories,
            total_fat_g        = EXCLUDED.total_fat_g,
            saturated_fat_g    = EXCLUDED.saturated_fat_g,
            trans_fat_g        = EXCLUDED.trans_fat_g,
            cholesterol_mg     = EXCLUDED.cholesterol_mg,
            sodium_mg          = EXCLUDED.sodium_mg,
            total_carbs_g      = EXCLUDED.total_carbs_g,
            fiber_g            = EXCLUDED.fiber_g,
            sugar_g            = EXCLUDED.sugar_g,
            protein_g          = EXCLUDED.protein_g,
            vitamin_a_rae_mcg  = EXCLUDED.vitamin_a_rae_mcg,
            vitamin_c_mg       = EXCLUDED.vitamin_c_mg,
            vitamin_d_mcg      = EXCLUDED.vitamin_d_mcg,
            vitamin_e_mg       = EXCLUDED.vitamin_e_mg,
            vitamin_k_mcg      = EXCLUDED.vitamin_k_mcg,
            vitamin_b6_mg      = EXCLUDED.vitamin_b6_mg,
            vitamin_b12_mcg    = EXCLUDED.vitamin_b12_mcg,
            calcium_mg         = EXCLUDED.calcium_mg,
            iron_mg            = EXCLUDED.iron_mg,
            magnesium_mg       = EXCLUDED.magnesium_mg,
            phosphorus_mg      = EXCLUDED.phosphorus_mg,
            potassium_mg       = EXCLUDED.potassium_mg,
            zinc_mg            = EXCLUDED.zinc_mg,
            nutri_score        = EXCLUDED.nutri_score,
            nutri_score_value  = EXCLUDED.nutri_score_value,
            nova_group         = EXCLUDED.nova_group,
            eco_score          = EXCLUDED.eco_score,
            source             = EXCLUDED.source,
            source_id          = EXCLUDED.source_id,
            confidence         = EXCLUDED.confidence,
            last_updated       = NOW()
        WHERE product_nutrition.source = 'open_food_facts'
           OR product_nutrition.source IS NULL
           OR product_nutrition.confidence < EXCLUDED.confidence
        "#,
    )
    .bind(product_id)
    .bind(serving_g)
    .bind(Option::<String>::Some("g".to_string()).filter(|_| serving_g.is_some()))
    .bind(&serving_size_text)
    .bind(calories)
    .bind(total_fat_g)
    .bind(saturated_fat_g)
    .bind(trans_fat_g)
    .bind(cholesterol_mg)
    .bind(sodium_mg)
    .bind(total_carbs_g)
    .bind(fiber_g)
    .bind(sugar_g)
    .bind(protein_g)
    .bind(vitamin_a_rae_mcg)
    .bind(vitamin_c_mg)
    .bind(vitamin_d_mcg)
    .bind(vitamin_e_mg)
    .bind(vitamin_k_mcg)
    .bind(vitamin_b6_mg)
    .bind(vitamin_b12_mcg)
    .bind(calcium_mg)
    .bind(iron_mg)
    .bind(magnesium_mg)
    .bind(phosphorus_mg)
    .bind(potassium_mg)
    .bind(zinc_mg)
    .bind(&nutri)
    .bind(rec.nutriscore_score)
    .bind(rec.nova_group)
    .bind(&eco)
    .bind("open_food_facts")
    .bind(&rec.code)
    .bind(0.85_f64)
    .execute(&db.pool)
    .await?;

    Ok(())
}

async fn upsert_ingredients(db: &Database, product_id: i64, rec: &OffRecord) -> Result<()> {
    let ingredients_text = if !rec.ingredients_text_en.is_empty() {
        rec.ingredients_text_en.clone()
    } else {
        rec.ingredients_text.clone()
    };

    let ingredients_list: Vec<String> = off_tags(&rec.ingredients_tags);
    let allergens: Vec<String> = off_tags(&rec.allergens_tags);
    let traces: Vec<String> = off_tags(&rec.traces_tags);
    let labels_parsed: Vec<String> = off_tags(&rec.labels_tags);
    let additives: Vec<String> = off_tags(&rec.additives_tags);

    let vegan = has_tag(&rec.labels_tags, "en:vegan");
    let vegetarian = has_tag(&rec.labels_tags, "en:vegetarian") || vegan;
    let gluten_free = has_tag(&rec.labels_tags, "en:gluten-free")
        || !has_tag(&rec.allergens_tags, "en:gluten");
    let dairy_free = !has_tag(&rec.allergens_tags, "en:milk");
    let kosher = has_tag(&rec.labels_tags, "en:kosher");
    let halal = has_tag(&rec.labels_tags, "en:halal");
    let organic = has_tag(&rec.labels_tags, "en:organic")
        || has_tag(&rec.labels_tags, "en:usda-organic");
    let non_gmo = has_tag(&rec.labels_tags, "en:no-gmos")
        || has_tag(&rec.labels_tags, "en:non-gmo");
    let palm_oil = rec.ingredients_from_palm_oil_n.unwrap_or(0) > 0;

    sqlx::query(
        r#"
        INSERT INTO product_ingredients (
            canonical_product_id,
            ingredients_text, ingredients_list, ingredients_count,
            allergens, traces,
            vegan, vegetarian, gluten_free, dairy_free, kosher, halal, organic, non_gmo,
            labels, additives,
            palm_oil,
            source, source_id, confidence
        ) VALUES (
            $1,
            $2, $3, $4,
            $5, $6,
            $7, $8, $9, $10, $11, $12, $13, $14,
            $15, $16,
            $17,
            $18, $19, $20
        )
        ON CONFLICT (canonical_product_id) DO UPDATE SET
            ingredients_text  = EXCLUDED.ingredients_text,
            ingredients_list  = EXCLUDED.ingredients_list,
            ingredients_count = EXCLUDED.ingredients_count,
            allergens         = EXCLUDED.allergens,
            traces            = EXCLUDED.traces,
            vegan             = EXCLUDED.vegan,
            vegetarian        = EXCLUDED.vegetarian,
            gluten_free       = EXCLUDED.gluten_free,
            dairy_free        = EXCLUDED.dairy_free,
            kosher            = EXCLUDED.kosher,
            halal             = EXCLUDED.halal,
            organic           = EXCLUDED.organic,
            non_gmo           = EXCLUDED.non_gmo,
            labels            = EXCLUDED.labels,
            additives         = EXCLUDED.additives,
            palm_oil          = EXCLUDED.palm_oil,
            source            = EXCLUDED.source,
            source_id         = EXCLUDED.source_id,
            confidence        = EXCLUDED.confidence,
            last_updated      = NOW()
        WHERE product_ingredients.source = 'open_food_facts'
           OR product_ingredients.source IS NULL
           OR product_ingredients.confidence < EXCLUDED.confidence
        "#,
    )
    .bind(product_id)
    .bind(if ingredients_text.is_empty() { None } else { Some(ingredients_text) })
    .bind(&ingredients_list)
    .bind(rec.ingredients_n)
    .bind(&allergens)
    .bind(&traces)
    .bind(vegan)
    .bind(vegetarian)
    .bind(gluten_free)
    .bind(dairy_free)
    .bind(kosher)
    .bind(halal)
    .bind(organic)
    .bind(non_gmo)
    .bind(&labels_parsed)
    .bind(&additives)
    .bind(palm_oil)
    .bind("open_food_facts")
    .bind(&rec.code)
    .bind(0.85_f64)
    .execute(&db.pool)
    .await?;

    Ok(())
}
