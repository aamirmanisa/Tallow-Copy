//! Import USDA FoodData Central Branded Foods CSV into canonical_products,
//! product_nutrition, and product_ingredients.
//!
//! Download:
//!   https://fdc.nal.usda.gov/fdc-datasets/FoodData_Central_branded_food_csv_YYYY-MM-DD.zip
//!
//! Usage:
//!   cargo run --bin import_usda -- --dir ./FoodData_Central_branded_food_csv_2024-10-31 \
//!       --db postgres://localhost/hackthecart
//!
//! Expects these files inside `--dir`:
//!   branded_food.csv, food.csv, food_nutrient.csv, nutrient.csv

use anyhow::{Context, Result};
use clap::Parser;
use hackthecart_importers::{canonical_id, normalize_brand, parse_size, CanonicalProduct, Database};
use indicatif::{ProgressBar, ProgressStyle};
use regex::Regex;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Parser, Debug)]
#[command(about = "Import USDA FoodData Central Branded Foods CSV")]
struct Args {
    /// Path to directory containing branded_food.csv, food_nutrient.csv, nutrient.csv, food.csv
    #[arg(long)]
    dir: String,

    /// Postgres connection string
    #[arg(long, default_value = "postgres://localhost/hackthecart")]
    db: String,

    /// Dry run — parse but do not write
    #[arg(long, default_value_t = false)]
    dry_run: bool,

    /// Optional row limit (for testing)
    #[arg(long)]
    limit: Option<u64>,
}

// USDA Nutrient ID → our column mapping
const NUTRIENT_MAP: &[(i32, &str)] = &[
    (1008, "calories"),           // Energy (kcal)
    (1062, "calories"),           // Energy (kJ) — convert to kcal
    (1003, "protein_g"),
    (1004, "total_fat_g"),
    (1258, "saturated_fat_g"),
    (1257, "trans_fat_g"),
    (1253, "cholesterol_mg"),
    (1093, "sodium_mg"),
    (1005, "total_carbs_g"),
    (1079, "fiber_g"),
    (2000, "sugar_g"),
    (1235, "added_sugar_g"),
    (1106, "vitamin_a_rae_mcg"),
    (1162, "vitamin_c_mg"),
    (1114, "vitamin_d_mcg"),
    (1109, "vitamin_e_mg"),
    (1185, "vitamin_k_mcg"),
    (1165, "thiamine_mg"),
    (1166, "riboflavin_mg"),
    (1167, "niacin_mg"),
    (1175, "vitamin_b6_mg"),
    (1177, "folate_mcg"),
    (1178, "vitamin_b12_mcg"),
    (1087, "calcium_mg"),
    (1089, "iron_mg"),
    (1090, "magnesium_mg"),
    (1091, "phosphorus_mg"),
    (1092, "potassium_mg"),
    (1095, "zinc_mg"),
    (1098, "copper_mg"),
    (1101, "manganese_mg"),
    (1103, "selenium_mcg"),
    (1057, "caffeine_mg"),
    (1018, "alcohol_g"),
    (1051, "water_g"),
];

#[derive(Debug, Deserialize)]
struct BrandedFoodRow {
    #[serde(default)]
    fdc_id: String,
    #[serde(default)]
    brand_owner: String,
    #[serde(default)]
    brand_name: String,
    #[serde(default)]
    gtin_upc: String,
    #[serde(default)]
    ingredients: String,
    #[serde(default)]
    serving_size: String,
    #[serde(default)]
    serving_size_unit: String,
    #[serde(default)]
    household_serving_fulltext: String,
    #[serde(default)]
    branded_food_category: String,
    #[serde(default)]
    package_weight: String,
    #[serde(default)]
    description: String,
}

#[derive(Debug, Deserialize)]
struct FoodRow {
    #[serde(default)]
    fdc_id: String,
    #[serde(default)]
    data_type: String,
    #[serde(default)]
    description: String,
}

#[derive(Debug, Deserialize)]
struct FoodNutrientRow {
    #[serde(default)]
    fdc_id: String,
    #[serde(default)]
    nutrient_id: String,
    #[serde(default)]
    amount: String,
}

/// fdc_id -> nutrient_id -> amount (amount already normalized into target col units)
type NutrientIndex = HashMap<i64, HashMap<i32, f64>>;

fn load_food_descriptions(path: &Path) -> Result<HashMap<i64, String>> {
    let mut out = HashMap::new();
    let mut rdr = csv::ReaderBuilder::new()
        .flexible(true)
        .from_path(path)
        .with_context(|| format!("opening {}", path.display()))?;
    for row in rdr.deserialize::<FoodRow>() {
        let row = match row {
            Ok(r) => r,
            Err(_) => continue,
        };
        if let Ok(fdc) = row.fdc_id.parse::<i64>() {
            out.insert(fdc, row.description);
        }
    }
    Ok(out)
}

fn load_nutrients(path: &Path) -> Result<NutrientIndex> {
    let mut idx: NutrientIndex = HashMap::new();
    let mut rdr = csv::ReaderBuilder::new()
        .flexible(true)
        .from_path(path)
        .with_context(|| format!("opening {}", path.display()))?;

    let pb = ProgressBar::new_spinner();
    pb.set_style(
        ProgressStyle::with_template("{spinner} food_nutrient: {pos} rows · {elapsed}").unwrap(),
    );

    let mut n: u64 = 0;
    for row in rdr.deserialize::<FoodNutrientRow>() {
        let row = match row {
            Ok(r) => r,
            Err(_) => continue,
        };
        let fdc: i64 = match row.fdc_id.parse() {
            Ok(v) => v,
            Err(_) => continue,
        };
        let nid: i32 = match row.nutrient_id.parse() {
            Ok(v) => v,
            Err(_) => continue,
        };
        let amt: f64 = match row.amount.parse() {
            Ok(v) => v,
            Err(_) => continue,
        };

        // only keep nutrients we actually map
        if !NUTRIENT_MAP.iter().any(|(id, _)| *id == nid) {
            continue;
        }

        idx.entry(fdc).or_default().insert(nid, amt);

        n += 1;
        if n % 100_000 == 0 {
            pb.set_position(n);
        }
    }
    pb.finish_with_message(format!("food_nutrient: {n} rows indexed"));
    Ok(idx)
}

/// Collapse a per-fdc nutrient map into our canonical column name -> value.
/// Handles the Energy (kJ) -> kcal conversion and prefers kcal when both present.
fn nutrients_for(fdc: i64, idx: &NutrientIndex) -> HashMap<&'static str, f64> {
    let mut out: HashMap<&'static str, f64> = HashMap::new();
    let Some(row) = idx.get(&fdc) else {
        return out;
    };
    // kcal preference
    if let Some(kcal) = row.get(&1008) {
        out.insert("calories", *kcal);
    } else if let Some(kj) = row.get(&1062) {
        out.insert("calories", *kj / 4.184);
    }
    for (nid, col) in NUTRIENT_MAP {
        if *nid == 1008 || *nid == 1062 {
            continue;
        }
        if let Some(v) = row.get(nid) {
            out.insert(*col, *v);
        }
    }
    out
}

fn detect_allergens(ingredients: &str) -> Vec<String> {
    let upper = ingredients.to_uppercase();
    let mut found: Vec<String> = Vec::new();

    if let Some(idx) = upper.find("CONTAINS:") {
        let contains_part = &upper[idx + 9..];
        let end = contains_part
            .find('.')
            .unwrap_or(contains_part.len())
            .min(200);
        let statement = &contains_part[..end];

        let allergen_keywords = [
            ("WHEAT", "wheat"),
            ("MILK", "milk"),
            ("DAIRY", "milk"),
            ("SOY", "soy"),
            ("SOYBEAN", "soy"),
            ("PEANUT", "peanut"),
            ("TREE NUT", "tree_nut"),
            ("ALMOND", "tree_nut"),
            ("CASHEW", "tree_nut"),
            ("WALNUT", "tree_nut"),
            ("PECAN", "tree_nut"),
            ("PISTACHIO", "tree_nut"),
            ("HAZELNUT", "tree_nut"),
            ("EGG", "egg"),
            ("FISH", "fish"),
            ("SHELLFISH", "shellfish"),
            ("SHRIMP", "shellfish"),
            ("CRAB", "shellfish"),
            ("LOBSTER", "shellfish"),
            ("SESAME", "sesame"),
            ("GLUTEN", "gluten"),
        ];

        for (keyword, tag) in allergen_keywords {
            if statement.contains(keyword) && !found.contains(&tag.to_string()) {
                found.push(tag.to_string());
            }
        }
    }

    found
}

fn detect_labels(ingredients: &str, description: &str) -> Vec<String> {
    let text = format!(
        "{} {}",
        ingredients.to_uppercase(),
        description.to_uppercase()
    );
    let mut labels = Vec::new();

    if text.contains("ORGANIC") {
        labels.push("organic".to_string());
    }
    if text.contains("NON-GMO") || text.contains("NON GMO") {
        labels.push("non_gmo".to_string());
    }
    if text.contains("GLUTEN FREE") || text.contains("GLUTEN-FREE") {
        labels.push("gluten_free".to_string());
    }
    if text.contains("KOSHER") {
        labels.push("kosher".to_string());
    }
    if text.contains("HALAL") {
        labels.push("halal".to_string());
    }
    if text.contains("VEGAN") {
        labels.push("vegan".to_string());
    }
    if text.contains("VEGETARIAN") {
        labels.push("vegetarian".to_string());
    }
    if text.contains("FAIR TRADE") {
        labels.push("fair_trade".to_string());
    }
    if text.contains("GRASS FED") {
        labels.push("grass_fed".to_string());
    }
    if text.contains("CAGE FREE") {
        labels.push("cage_free".to_string());
    }
    if text.contains("FREE RANGE") {
        labels.push("free_range".to_string());
    }

    labels
}

fn detect_vegan(ingredients: &str) -> bool {
    let non_vegan_keywords = [
        "MILK", "CREAM", "BUTTER", "CHEESE", "WHEY", "CASEIN", "LACTOSE", "EGG", "HONEY",
        "GELATIN", "LARD", "TALLOW", "ANCHOV", "FISH", "CHICKEN", "BEEF", "PORK", "MEAT",
        "BACON", "HAM", "TURKEY", "SHELLFISH", "SHRIMP", "CARMINE", "COCHINEAL", "SHELLAC",
    ];
    let upper = ingredients.to_uppercase();
    !non_vegan_keywords.iter().any(|k| upper.contains(k))
}

fn detect_vegetarian(ingredients: &str) -> bool {
    let non_veg_keywords = [
        "CHICKEN", "BEEF", "PORK", "MEAT", "BACON", "HAM", "TURKEY", "LARD", "TALLOW", "GELATIN",
        "FISH", "ANCHOV", "SHELLFISH", "SHRIMP", "RENNET",
    ];
    let upper = ingredients.to_uppercase();
    !non_veg_keywords.iter().any(|k| upper.contains(k))
}

fn extract_additives(ingredients: &str, re: &Regex) -> Vec<String> {
    let mut out = Vec::new();
    for m in re.find_iter(ingredients) {
        let s = m.as_str().to_uppercase();
        if !out.contains(&s) {
            out.push(s);
        }
    }
    out
}

/// Split ingredients list by commas, respecting parentheses for sub-ingredients.
fn split_ingredients(s: &str) -> Vec<String> {
    // Trim leading/trailing " CONTAINS: ..." statement — we want only the actual list.
    let trimmed = match s.to_uppercase().find("CONTAINS:") {
        Some(idx) => &s[..idx],
        None => s,
    };
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut cur = String::new();
    for ch in trimmed.chars() {
        match ch {
            '(' | '[' | '{' => {
                depth += 1;
                cur.push(ch);
            }
            ')' | ']' | '}' => {
                depth -= 1;
                cur.push(ch);
            }
            ',' if depth == 0 => {
                let item = cur.trim().trim_end_matches('.').trim().to_string();
                if !item.is_empty() {
                    out.push(item);
                }
                cur.clear();
            }
            _ => cur.push(ch),
        }
    }
    let last = cur.trim().trim_end_matches('.').trim().to_string();
    if !last.is_empty() {
        out.push(last);
    }
    out
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();

    let dir = PathBuf::from(&args.dir);
    let branded_path = dir.join("branded_food.csv");
    let food_nutrient_path = dir.join("food_nutrient.csv");
    let food_path = dir.join("food.csv");

    let db = if args.dry_run {
        None
    } else {
        Some(Database::connect(&args.db).await.context("db connect")?)
    };

    println!("Loading food.csv descriptions…");
    let food_desc = if food_path.exists() {
        load_food_descriptions(&food_path)?
    } else {
        HashMap::new()
    };
    println!("  {} food descriptions loaded", food_desc.len());

    println!("Indexing food_nutrient.csv (this may take a while)…");
    let nutrients = load_nutrients(&food_nutrient_path)?;
    println!("  {} fdc_ids have nutrients", nutrients.len());

    let additive_re = Regex::new(r"\bE\d{3,4}[a-z]?\b").unwrap();

    let mut rdr = csv::ReaderBuilder::new()
        .flexible(true)
        .from_path(&branded_path)
        .with_context(|| format!("opening {}", branded_path.display()))?;

    let pb = ProgressBar::new_spinner();
    pb.set_style(
        ProgressStyle::with_template("{spinner} branded_food: {pos} rows · {elapsed}").unwrap(),
    );

    let mut imported = 0u64;
    let mut skipped = 0u64;

    for result in rdr.deserialize::<BrandedFoodRow>() {
        if let Some(limit) = args.limit {
            if imported >= limit {
                break;
            }
        }

        let row = match result {
            Ok(r) => r,
            Err(_) => {
                skipped += 1;
                continue;
            }
        };

        let brand_raw = if !row.brand_owner.is_empty() {
            &row.brand_owner
        } else {
            &row.brand_name
        };

        // description may come from branded_food or food.csv
        let fdc_id_num: Option<i64> = row.fdc_id.parse().ok();
        let description = if !row.description.is_empty() {
            row.description.clone()
        } else {
            fdc_id_num
                .and_then(|f| food_desc.get(&f).cloned())
                .unwrap_or_default()
        };

        if brand_raw.is_empty() || description.is_empty() {
            skipped += 1;
            continue;
        }

        let (size_value, size_unit) = match parse_size(&row.package_weight) {
            Some(v) => (Some(v.0), Some(v.1)),
            None => {
                let sv: Option<f64> = row.serving_size.parse().ok();
                (
                    sv,
                    if row.serving_size_unit.is_empty() {
                        None
                    } else {
                        Some(row.serving_size_unit.clone())
                    },
                )
            }
        };

        let id = canonical_id(
            brand_raw,
            &description,
            size_value.unwrap_or(0.0),
            size_unit.as_deref().unwrap_or(""),
        );

        let product = CanonicalProduct {
            id: id.clone(),
            upc: if row.gtin_upc.is_empty() {
                None
            } else {
                Some(row.gtin_upc.clone())
            },
            brand: normalize_brand(brand_raw),
            name: description.clone(),
            size_value,
            size_unit,
            category: if row.branded_food_category.is_empty() {
                None
            } else {
                Some(row.branded_food_category.clone())
            },
            image_url: None,
            source: "usda_fdc".to_string(),
            trust_score: 1.0,
            extra: serde_json::json!({ "fdc_id": row.fdc_id }),
        };

        // Nutrients
        let nut_cols: HashMap<&'static str, f64> = match fdc_id_num {
            Some(f) => nutrients_for(f, &nutrients),
            None => HashMap::new(),
        };

        // Ingredient parsing
        let ingredients_raw = row.ingredients.trim().to_string();
        let parsed_ingredients = split_ingredients(&ingredients_raw);
        let allergens = detect_allergens(&ingredients_raw);
        let labels = detect_labels(&ingredients_raw, &description);
        let additives = extract_additives(&ingredients_raw, &additive_re);
        let is_vegan = !ingredients_raw.is_empty() && detect_vegan(&ingredients_raw);
        let is_vegetarian = !ingredients_raw.is_empty() && detect_vegetarian(&ingredients_raw);

        if let Some(db) = &db {
            insert_product(db, &product).await?;
            if !nut_cols.is_empty() {
                insert_nutrition(db, &id, &nut_cols, &row.serving_size, &row.serving_size_unit)
                    .await?;
            }
            if !ingredients_raw.is_empty() {
                insert_ingredients(
                    db,
                    &id,
                    &ingredients_raw,
                    &parsed_ingredients,
                    &allergens,
                    &labels,
                    &additives,
                    is_vegan,
                    is_vegetarian,
                )
                .await?;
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

async fn insert_product(db: &Database, p: &CanonicalProduct) -> Result<()> {
    sqlx::query(
        r#"
        INSERT INTO canonical_products
            (id, upc, brand, name, size_value, size_unit, category, image_url, source, trust_score, extra)
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)
        ON CONFLICT (id) DO UPDATE SET
            upc = COALESCE(canonical_products.upc, EXCLUDED.upc),
            category = COALESCE(canonical_products.category, EXCLUDED.category),
            extra = canonical_products.extra || EXCLUDED.extra
        "#,
    )
    .bind(&p.id)
    .bind(&p.upc)
    .bind(&p.brand)
    .bind(&p.name)
    .bind(p.size_value)
    .bind(&p.size_unit)
    .bind(&p.category)
    .bind(&p.image_url)
    .bind(&p.source)
    .bind(p.trust_score)
    .bind(&p.extra)
    .execute(&db.pool)
    .await?;
    Ok(())
}

/// Bulk upsert nutrition row. Builds dynamic SQL so we only send columns we have.
async fn insert_nutrition(
    db: &Database,
    canonical_product_id: &str,
    cols: &HashMap<&'static str, f64>,
    serving_size: &str,
    serving_size_unit: &str,
) -> Result<()> {
    // Stable column order for deterministic SQL
    let mut ordered: Vec<(&'static str, f64)> =
        cols.iter().map(|(k, v)| (*k, *v)).collect();
    ordered.sort_by_key(|(k, _)| *k);

    let mut col_names: Vec<&str> = vec!["canonical_product_id"];
    let mut placeholders: Vec<String> = vec!["$1".to_string()];
    let mut update_clauses: Vec<String> = Vec::new();
    let mut n = 1;

    for (col, _) in &ordered {
        n += 1;
        col_names.push(*col);
        placeholders.push(format!("${n}"));
        update_clauses.push(format!("{col} = EXCLUDED.{col}"));
    }

    // serving_size_value / serving_size_unit
    let serving_value: Option<f64> = serving_size.parse().ok();
    n += 1;
    col_names.push("serving_size_value");
    placeholders.push(format!("${n}"));
    update_clauses.push("serving_size_value = EXCLUDED.serving_size_value".to_string());

    n += 1;
    col_names.push("serving_size_unit");
    placeholders.push(format!("${n}"));
    update_clauses.push("serving_size_unit = EXCLUDED.serving_size_unit".to_string());

    let sql = format!(
        "INSERT INTO product_nutrition ({cols}) VALUES ({vals}) \
         ON CONFLICT (canonical_product_id) DO UPDATE SET {upd}",
        cols = col_names.join(","),
        vals = placeholders.join(","),
        upd = update_clauses.join(","),
    );

    let mut q = sqlx::query(&sql).bind(canonical_product_id);
    for (_, v) in &ordered {
        q = q.bind(*v);
    }
    q = q.bind(serving_value);
    q = q.bind(if serving_size_unit.is_empty() {
        None
    } else {
        Some(serving_size_unit.to_string())
    });

    q.execute(&db.pool).await?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn insert_ingredients(
    db: &Database,
    canonical_product_id: &str,
    raw: &str,
    parsed: &[String],
    allergens: &[String],
    labels: &[String],
    additives: &[String],
    is_vegan: bool,
    is_vegetarian: bool,
) -> Result<()> {
    sqlx::query(
        r#"
        INSERT INTO product_ingredients
            (canonical_product_id, raw_text, parsed, allergens, labels, additives, is_vegan, is_vegetarian)
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8)
        ON CONFLICT (canonical_product_id) DO UPDATE SET
            raw_text      = EXCLUDED.raw_text,
            parsed        = EXCLUDED.parsed,
            allergens     = EXCLUDED.allergens,
            labels        = EXCLUDED.labels,
            additives     = EXCLUDED.additives,
            is_vegan      = EXCLUDED.is_vegan,
            is_vegetarian = EXCLUDED.is_vegetarian
        "#,
    )
    .bind(canonical_product_id)
    .bind(raw)
    .bind(parsed)
    .bind(allergens)
    .bind(labels)
    .bind(additives)
    .bind(is_vegan)
    .bind(is_vegetarian)
    .execute(&db.pool)
    .await?;
    Ok(())
}
