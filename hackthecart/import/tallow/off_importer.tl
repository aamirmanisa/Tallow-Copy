// off_importer.tl — Open Food Facts parquet ingestion
// Downloads the OFF product-database parquet snapshot, streams records,
// filters by UPCs known to canonical_product, and upserts nutrition,
// ingredients, allergens, and image_url enrichment.

const OFF_PARQUET_URL = "https://huggingface.co/datasets/openfoodfacts/product-database/resolve/main/products.parquet"

struct OFFRecord {
    code:          String,
    product_name:  String?,
    brands:        String?,
    nutriments:    Map<String, f64>,
    ingredients:   String?,
    allergens:     String?,
    image_url:     String?
}

@legal(
    basis:         .public_data,
    purpose:       "nutrition enrichment for grocery comparison",
    personal_data: false,
    jurisdiction:  [.us, .eu],
    retain_for:    365.days,
    robots_txt:    .respect,
    rate_limit:    1.per_second
)
fn import_off_for_known_upcs(limit: u32) -> Result<u32> {
    log.info("downloading OFF parquet snapshot ({OFF_PARQUET_URL})")
    let resp = fetch(OFF_PARQUET_URL,
        timeout: 30.minutes,
        headers: {"User-Agent": "hackthecart-tallow/0.1"}
    )?
    if resp.status != 200 { bail "OFF download failed: {resp.status}" }

    let tmp_path = "/tmp/off-products.parquet"
    tallow.fs.write_bytes(tmp_path, resp.body)?

    let known_upcs = db_query_known_upcs()?
    let upc_set: Set<String> = Set.from(known_upcs)

    var enriched: u32 = 0
    let stream = tallow.parquet.stream_records::<OFFRecord>(tmp_path)?
    for rec in stream {
        if !upc_set.contains(rec.code) { continue }
        db_upsert_canonical_nutrition(
            upc:        rec.code,
            nutrition:  rec.nutriments,
            ingredients: rec.ingredients,
            allergens:  rec.allergens,
            image_url:  rec.image_url,
            source:     "openfoodfacts"
        )?
        enriched = enriched + 1
        if enriched >= limit { break }
    }
    Ok(enriched)
}

fn db_query_known_upcs() -> Result<[]String> {
    let rows = tallow.db.query("SELECT upc FROM canonical_product WHERE upc IS NOT NULL")?
    let upcs = rows.map { r -> r.get_string("upc") }
    Ok(upcs)
}

fn db_upsert_canonical_nutrition(
    upc:         String,
    nutrition:   Map<String, f64>,
    ingredients: String?,
    allergens:   String?,
    image_url:   String?,
    source:      String
) -> Result<()> {
    let nutrition_json = tallow.json.stringify(nutrition)
    tallow.db.execute(
        "UPDATE canonical_product
            SET nutrition   = COALESCE($1, nutrition),
                ingredients = COALESCE($2, ingredients),
                allergens   = COALESCE($3, allergens),
                image_url   = COALESCE(image_url, $4),
                enrichment_source = $5,
                enriched_at = NOW()
          WHERE upc = $6",
        [nutrition_json, ingredients, allergens, image_url, source, upc]
    )?
    Ok(())
}
