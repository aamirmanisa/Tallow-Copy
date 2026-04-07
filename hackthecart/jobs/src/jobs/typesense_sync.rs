use sqlx::PgPool;
use serde::{Serialize, Deserialize};
use tracing::{info, error, warn};

#[derive(Debug, Serialize, Deserialize, Default)]
pub struct TypesenseDocument {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub brand: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subcategory: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size_value: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size_unit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pack_count: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pack_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub upc: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_url: Option<String>,

    pub available_chains: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub available_store_ids: Option<Vec<i64>>,
    pub store_count: i32,

    pub current_min_price_cents: i64,
    pub current_max_price_cents: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_min_unit_price_cents: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit_price_unit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price_per_calorie: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price_per_protein_g: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub historical_min_30d: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub historical_avg_90d: Option<i64>,
    pub is_below_avg: bool,

    pub is_on_sale: bool,
    pub discount_percent: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub has_coupon: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub has_loyalty_price: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_clearance: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clearance_tier: Option<String>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub vegan: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vegetarian: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gluten_free: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dairy_free: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kosher: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub halal: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub organic: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub non_gmo: Option<bool>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub allergens: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub traces: Option<Vec<String>>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub calories: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub protein_g: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_carbs_g: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sugar_g: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fiber_g: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_fat_g: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sodium_mg: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nutri_score: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nova_group: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub eco_score: Option<String>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub snap_eligible: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wic_eligible: Option<bool>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub labels: Option<Vec<String>>,

    pub is_store_brand: bool,

    pub popularity_score: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub view_count: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub watchlist_count: Option<i64>,

    pub last_price_update: i64,
}

const SYNC_QUERY: &str = r#"
SELECT
    p.id::text AS id,
    p.name,
    p.brand,
    p.category,
    p.upc,
    p.image_url,
    p.pack_count,
    p.size_value,
    p.size_unit,
    CASE
        WHEN p.pack_count IS NULL OR p.pack_count <= 1 THEN 'single'
        WHEN p.pack_count <= 12 THEN 'multi'
        ELSE 'bulk'
    END as pack_type,

    COALESCE(array_agg(DISTINCT s.chain) FILTER (WHERE s.chain IS NOT NULL), '{}') as available_chains,
    COALESCE(array_agg(DISTINCT s.id) FILTER (WHERE s.id IS NOT NULL), '{}') as available_store_ids,
    COUNT(DISTINCT sl.store_id)::int as store_count,

    COALESCE(MIN(cp.price_cents), 0) as current_min_price_cents,
    COALESCE(MAX(cp.price_cents), 0) as current_max_price_cents,
    MIN(cp.unit_price_cents) as current_min_unit_price_cents,
    MIN(cp.unit_price_unit) as unit_price_unit,

    pn.calories,
    pn.protein_g,
    pn.total_carbs_g,
    pn.sugar_g,
    pn.fiber_g,
    pn.total_fat_g,
    pn.sodium_mg,
    pn.nutri_score,
    pn.nova_group,
    pn.eco_score,

    CASE WHEN pn.calories > 0 THEN MIN(cp.price_cents)::float / (pn.calories / 100.0) ELSE NULL END as price_per_calorie,
    CASE WHEN pn.protein_g > 0 THEN MIN(cp.price_cents)::float / pn.protein_g ELSE NULL END as price_per_protein_g,

    pi.vegan, pi.vegetarian, pi.gluten_free, pi.dairy_free,
    pi.kosher, pi.halal, pi.organic, pi.non_gmo,
    pi.allergens, pi.traces, pi.labels,

    p.snap_eligible,
    p.wic_eligible,

    BOOL_OR(pr.promo_type IS NOT NULL) as is_on_sale,

    COALESCE(EXTRACT(EPOCH FROM MAX(po.observed_at))::bigint, 0) as last_price_update

FROM canonical_products p
LEFT JOIN product_nutrition pn ON pn.canonical_product_id = p.id
LEFT JOIN product_ingredients pi ON pi.canonical_product_id = p.id
LEFT JOIN store_listings sl ON sl.canonical_product_id = p.id AND sl.is_active
LEFT JOIN stores s ON s.id = sl.store_id
LEFT JOIN confirmed_prices cp ON cp.canonical_product_id = p.id AND cp.store_id = sl.store_id
LEFT JOIN promotions pr ON pr.store_listing_id = sl.id AND pr.valid_until > NOW()
LEFT JOIN price_observations po ON po.store_listing_id = sl.id
WHERE p.updated_at > NOW() - INTERVAL '1 day' OR $1 = true
GROUP BY p.id, pn.calories, pn.protein_g, pn.total_carbs_g, pn.sugar_g, pn.fiber_g,
         pn.total_fat_g, pn.sodium_mg, pn.nutri_score, pn.nova_group, pn.eco_score,
         pi.vegan, pi.vegetarian, pi.gluten_free, pi.dairy_free, pi.kosher, pi.halal,
         pi.organic, pi.non_gmo, pi.allergens, pi.traces, pi.labels
LIMIT 50000
"#;

pub async fn sync_products_to_typesense(pool: &PgPool) -> anyhow::Result<()> {
    sync_products_to_typesense_inner(pool, false).await
}

pub async fn sync_products_to_typesense_full(pool: &PgPool) -> anyhow::Result<()> {
    sync_products_to_typesense_inner(pool, true).await
}

async fn sync_products_to_typesense_inner(pool: &PgPool, full_sync: bool) -> anyhow::Result<()> {
    let typesense_url = std::env::var("TYPESENSE_URL").unwrap_or_else(|_| "http://localhost:8108".into());
    let typesense_key = std::env::var("TYPESENSE_API_KEY").unwrap_or_else(|_| "xyz".into());

    info!("Starting Typesense product sync (full={})", full_sync);

    if let Err(e) = ensure_collection(&typesense_url, &typesense_key).await {
        error!("Failed to ensure Typesense collection: {}", e);
    }

    // Execute the rich JOIN query. Use dynamic row access so we don't need
    // strict column-type matching against the concrete struct; this also
    // tolerates schema drift in optional columns.
    let rows = match sqlx::query(SYNC_QUERY).bind(full_sync).fetch_all(pool).await {
        Ok(rows) => rows,
        Err(e) => {
            warn!("Rich sync query failed ({}); falling back to minimal sync", e);
            return minimal_sync(pool, &typesense_url, &typesense_key).await;
        }
    };

    info!("Syncing {} products to Typesense", rows.len());

    use sqlx::Row;
    let mut payload = String::new();
    for row in rows {
        let doc = TypesenseDocument {
            id: row.try_get::<String, _>("id").unwrap_or_default(),
            name: row.try_get::<String, _>("name").unwrap_or_default(),
            brand: row.try_get::<Option<String>, _>("brand").ok().flatten(),
            category: row.try_get::<Option<String>, _>("category").ok().flatten(),
            subcategory: None,
            size_value: row.try_get::<Option<f32>, _>("size_value").ok().flatten(),
            size_unit: row.try_get::<Option<String>, _>("size_unit").ok().flatten(),
            pack_count: row.try_get::<Option<i32>, _>("pack_count").ok().flatten(),
            pack_type: row.try_get::<Option<String>, _>("pack_type").ok().flatten(),
            upc: row.try_get::<Option<String>, _>("upc").ok().flatten(),
            image_url: row.try_get::<Option<String>, _>("image_url").ok().flatten(),

            available_chains: row.try_get::<Vec<String>, _>("available_chains").unwrap_or_default(),
            available_store_ids: row.try_get::<Vec<i64>, _>("available_store_ids").ok(),
            store_count: row.try_get::<i32, _>("store_count").unwrap_or(0),

            current_min_price_cents: row.try_get::<i64, _>("current_min_price_cents").unwrap_or(0),
            current_max_price_cents: row.try_get::<i64, _>("current_max_price_cents").unwrap_or(0),
            current_min_unit_price_cents: row.try_get::<Option<i64>, _>("current_min_unit_price_cents").ok().flatten(),
            unit_price_unit: row.try_get::<Option<String>, _>("unit_price_unit").ok().flatten(),
            price_per_calorie: row.try_get::<Option<f64>, _>("price_per_calorie").ok().flatten().map(|x| x as f32),
            price_per_protein_g: row.try_get::<Option<f64>, _>("price_per_protein_g").ok().flatten().map(|x| x as f32),
            historical_min_30d: None,
            historical_avg_90d: None,
            is_below_avg: false,

            is_on_sale: row.try_get::<Option<bool>, _>("is_on_sale").ok().flatten().unwrap_or(false),
            discount_percent: 0.0,
            has_coupon: None,
            has_loyalty_price: None,
            is_clearance: None,
            clearance_tier: None,

            vegan: row.try_get::<Option<bool>, _>("vegan").ok().flatten(),
            vegetarian: row.try_get::<Option<bool>, _>("vegetarian").ok().flatten(),
            gluten_free: row.try_get::<Option<bool>, _>("gluten_free").ok().flatten(),
            dairy_free: row.try_get::<Option<bool>, _>("dairy_free").ok().flatten(),
            kosher: row.try_get::<Option<bool>, _>("kosher").ok().flatten(),
            halal: row.try_get::<Option<bool>, _>("halal").ok().flatten(),
            organic: row.try_get::<Option<bool>, _>("organic").ok().flatten(),
            non_gmo: row.try_get::<Option<bool>, _>("non_gmo").ok().flatten(),

            allergens: row.try_get::<Option<Vec<String>>, _>("allergens").ok().flatten(),
            traces: row.try_get::<Option<Vec<String>>, _>("traces").ok().flatten(),

            calories: row.try_get::<Option<f32>, _>("calories").ok().flatten(),
            protein_g: row.try_get::<Option<f32>, _>("protein_g").ok().flatten(),
            total_carbs_g: row.try_get::<Option<f32>, _>("total_carbs_g").ok().flatten(),
            sugar_g: row.try_get::<Option<f32>, _>("sugar_g").ok().flatten(),
            fiber_g: row.try_get::<Option<f32>, _>("fiber_g").ok().flatten(),
            total_fat_g: row.try_get::<Option<f32>, _>("total_fat_g").ok().flatten(),
            sodium_mg: row.try_get::<Option<f32>, _>("sodium_mg").ok().flatten(),
            nutri_score: row.try_get::<Option<String>, _>("nutri_score").ok().flatten(),
            nova_group: row.try_get::<Option<i32>, _>("nova_group").ok().flatten(),
            eco_score: row.try_get::<Option<String>, _>("eco_score").ok().flatten(),

            snap_eligible: row.try_get::<Option<bool>, _>("snap_eligible").ok().flatten(),
            wic_eligible: row.try_get::<Option<bool>, _>("wic_eligible").ok().flatten(),

            labels: row.try_get::<Option<Vec<String>>, _>("labels").ok().flatten(),

            is_store_brand: false,
            popularity_score: 0.0,
            view_count: None,
            watchlist_count: None,

            last_price_update: row.try_get::<i64, _>("last_price_update").unwrap_or(0),
        };
        payload.push_str(&serde_json::to_string(&doc)?);
        payload.push('\n');
    }

    post_bulk(&typesense_url, &typesense_key, payload).await
}

async fn minimal_sync(pool: &PgPool, typesense_url: &str, typesense_key: &str) -> anyhow::Result<()> {
    let products: Vec<(i64, String, Option<String>, Option<String>, Option<String>, Option<String>)> = sqlx::query_as(
        r#"SELECT id, name, brand, category, upc, image_url
           FROM canonical_products
           WHERE updated_at > NOW() - INTERVAL '1 day'
           LIMIT 10000"#
    )
    .fetch_all(pool)
    .await?;

    info!("Minimal syncing {} products to Typesense", products.len());

    let mut payload = String::new();
    for (id, name, brand, category, upc, image_url) in products {
        let doc = TypesenseDocument {
            id: id.to_string(),
            name,
            brand,
            category,
            upc,
            image_url,
            ..Default::default()
        };
        payload.push_str(&serde_json::to_string(&doc)?);
        payload.push('\n');
    }

    post_bulk(typesense_url, typesense_key, payload).await
}

async fn post_bulk(typesense_url: &str, typesense_key: &str, payload: String) -> anyhow::Result<()> {
    let client = reqwest::Client::new();
    let response = client
        .post(format!("{}/collections/products/documents/import?action=upsert", typesense_url))
        .header("X-TYPESENSE-API-KEY", typesense_key)
        .header("Content-Type", "text/plain")
        .body(payload)
        .send()
        .await?;

    if response.status().is_success() {
        info!("Typesense sync completed");
    } else {
        error!("Typesense sync failed: {}", response.status());
    }
    Ok(())
}

pub async fn ensure_collection(typesense_url: &str, typesense_key: &str) -> anyhow::Result<()> {
    let schema = serde_json::json!({
        "name": "products",
        "fields": [
            {"name": "id", "type": "string"},
            {"name": "name", "type": "string"},
            {"name": "brand", "type": "string", "facet": true, "optional": true},
            {"name": "category", "type": "string", "facet": true, "optional": true},
            {"name": "subcategory", "type": "string", "facet": true, "optional": true},
            {"name": "size_value", "type": "float", "optional": true},
            {"name": "size_unit", "type": "string", "optional": true},
            {"name": "pack_count", "type": "int32", "facet": true, "optional": true},
            {"name": "pack_type", "type": "string", "facet": true, "optional": true},
            {"name": "upc", "type": "string", "optional": true},
            {"name": "image_url", "type": "string", "optional": true},

            {"name": "available_chains", "type": "string[]", "facet": true},
            {"name": "available_store_ids", "type": "int64[]", "optional": true},
            {"name": "store_count", "type": "int32", "facet": true},

            {"name": "current_min_price_cents", "type": "int64", "facet": true},
            {"name": "current_max_price_cents", "type": "int64", "facet": true},
            {"name": "current_min_unit_price_cents", "type": "int64", "facet": true, "optional": true},
            {"name": "unit_price_unit", "type": "string", "facet": true, "optional": true},
            {"name": "price_per_calorie", "type": "float", "facet": true, "optional": true},
            {"name": "price_per_protein_g", "type": "float", "facet": true, "optional": true},
            {"name": "historical_min_30d", "type": "int64", "optional": true},
            {"name": "historical_avg_90d", "type": "int64", "optional": true},
            {"name": "is_below_avg", "type": "bool", "facet": true},

            {"name": "is_on_sale", "type": "bool", "facet": true},
            {"name": "discount_percent", "type": "float", "facet": true},
            {"name": "has_coupon", "type": "bool", "facet": true, "optional": true},
            {"name": "has_loyalty_price", "type": "bool", "facet": true, "optional": true},
            {"name": "is_clearance", "type": "bool", "facet": true, "optional": true},
            {"name": "clearance_tier", "type": "string", "facet": true, "optional": true},

            {"name": "vegan", "type": "bool", "facet": true, "optional": true},
            {"name": "vegetarian", "type": "bool", "facet": true, "optional": true},
            {"name": "gluten_free", "type": "bool", "facet": true, "optional": true},
            {"name": "dairy_free", "type": "bool", "facet": true, "optional": true},
            {"name": "kosher", "type": "bool", "facet": true, "optional": true},
            {"name": "halal", "type": "bool", "facet": true, "optional": true},
            {"name": "organic", "type": "bool", "facet": true, "optional": true},
            {"name": "non_gmo", "type": "bool", "facet": true, "optional": true},

            {"name": "allergens", "type": "string[]", "facet": true, "optional": true},
            {"name": "traces", "type": "string[]", "facet": true, "optional": true},

            {"name": "calories", "type": "float", "facet": true, "optional": true},
            {"name": "protein_g", "type": "float", "facet": true, "optional": true},
            {"name": "total_carbs_g", "type": "float", "facet": true, "optional": true},
            {"name": "sugar_g", "type": "float", "facet": true, "optional": true},
            {"name": "fiber_g", "type": "float", "facet": true, "optional": true},
            {"name": "total_fat_g", "type": "float", "facet": true, "optional": true},
            {"name": "sodium_mg", "type": "float", "facet": true, "optional": true},
            {"name": "nutri_score", "type": "string", "facet": true, "optional": true},
            {"name": "nova_group", "type": "int32", "facet": true, "optional": true},
            {"name": "eco_score", "type": "string", "facet": true, "optional": true},

            {"name": "snap_eligible", "type": "bool", "facet": true, "optional": true},
            {"name": "wic_eligible", "type": "bool", "facet": true, "optional": true},

            {"name": "labels", "type": "string[]", "facet": true, "optional": true},

            {"name": "is_store_brand", "type": "bool", "facet": true},

            {"name": "popularity_score", "type": "float"},
            {"name": "view_count", "type": "int64", "optional": true},
            {"name": "watchlist_count", "type": "int64", "optional": true},

            {"name": "last_price_update", "type": "int64"}
        ],
        "default_sorting_field": "popularity_score"
    });

    let client = reqwest::Client::new();
    let response = client
        .post(format!("{}/collections", typesense_url))
        .header("X-TYPESENSE-API-KEY", typesense_key)
        .json(&schema)
        .send()
        .await?;

    if !response.status().is_success() && response.status().as_u16() != 409 {
        anyhow::bail!("Failed to create Typesense collection: {}", response.status());
    }

    Ok(())
}
