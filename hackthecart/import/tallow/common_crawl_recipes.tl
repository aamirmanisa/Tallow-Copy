// common_crawl_recipes.tl — schema.org Recipe JSON-LD harvest from CC WARCs

const CC_INDEX_BASE = "https://data.commoncrawl.org/crawl-data"
const CURRENT_INDEX = "CC-MAIN-2026-14"

struct Recipe {
    name:           String,
    ingredients:    []String,
    instructions:   []String?,
    yield:          String?,
    cook_time:      String?,
    source_url:     String,
    image:          String?
}

@legal(
    basis:         .public_data,
    purpose:       "schema.org Recipe harvest for recipe->basket feature",
    personal_data: false,
    jurisdiction:  [.us, .global],
    retain_for:    365.days,
    robots_txt:    .ignore_if_legal,
    rate_limit:    .per_second(50)
)
fn harvest_recipes(limit_warcs: u32) -> Result<u32> {
    let index_url = "{CC_INDEX_BASE}/{CURRENT_INDEX}/warc.paths.gz"
    let idx_resp = fetch(index_url, timeout: 60.seconds)?
    if idx_resp.status != 200 { bail "warc index {idx_resp.status}" }
    let warcs = tallow.compress.gunzip(idx_resp.body)?
        .text()
        .lines()
        .take(limit_warcs as usize)

    let pool = IPPool.distributed(
        nodes:             ["127.0.0.1"],
        total_connections: 200,
        coordination:      .gossip
    )

    var total: u32 = 0
    let warc_results = pool.map(warcs) { warc_path ->
        let url = "{CC_INDEX_BASE}/{warc_path}"
        let resp = fetch(url, timeout: 30.minutes)?
        let recs = parse_warc_for_recipes(resp.body)?
        recs
    }

    for r in warc_results.filter_ok() {
        for rec in r {
            db_upsert_recipe(rec)?
            total = total + 1
        }
    }
    Ok(total)
}

fn parse_warc_for_recipes(warc: Bytes) -> Result<[]Recipe> {
    var recipes: []Recipe = []
    let records = tallow.warc.stream(warc)?
    for rec in records {
        if rec.content_type != "text/html" { continue }
        let html = rec.body.text()
        let json_lds = extract_jsonld(html)
        for blob in json_lds {
            if let Some(parsed) = try_parse_recipe(blob, rec.target_url) {
                recipes.push(parsed)
            }
        }
    }
    Ok(recipes)
}

fn extract_jsonld(html: String) -> []String {
    let doc = tallow.html.parse(html.as_bytes())
    doc.select("script[type='application/ld+json']")
        .map { el -> el.text() }
}

fn try_parse_recipe(blob: String, source_url: String) -> Recipe? {
    let parsed = blob.parse::<Map<String, Any>>().unwrap_or(Map.new())
    let t = parsed.get("@type").map { v -> v.as_string() }.unwrap_or("")
    if t != "Recipe" { return None }
    Some(Recipe {
        name:         parsed.get("name").map { v -> v.as_string() }.unwrap_or(""),
        ingredients:  parsed.get("recipeIngredient").map { v -> v.as_string_array() }.unwrap_or([]),
        instructions: parsed.get("recipeInstructions").map { v -> v.as_string_array() },
        yield:        parsed.get("recipeYield").map { v -> v.as_string() },
        cook_time:    parsed.get("cookTime").map { v -> v.as_string() },
        source_url:   source_url,
        image:        parsed.get("image").map { v -> v.as_string() }
    })
}

fn db_upsert_recipe(r: Recipe) -> Result<()> {
    let conn = tallow.db.connect(tallow.env.get("HTC_PG_URL").unwrap_or("postgres://localhost/hackthecart"))?
    conn.exec(
        "INSERT INTO recipe (name, ingredients, instructions, yield, cook_time, source_url, image)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         ON CONFLICT (source_url) DO NOTHING",
        [r.name, r.ingredients, r.instructions, r.yield, r.cook_time, r.source_url, r.image]
    )?
    Ok(())
}
