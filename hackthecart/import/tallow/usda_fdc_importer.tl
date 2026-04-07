// usda_fdc_importer.tl — USDA FoodData Central nutrition gap-filling

const USDA_BASE = "https://api.nal.usda.gov/fdc/v1/foods/search"

struct FdcFood {
    fdcId:           u64,
    description:     String,
    foodNutrients:   []FdcNutrient
}

struct FdcNutrient {
    nutrientName: String,
    value:        f64,
    unitName:     String
}

struct FdcResponse { foods: []FdcFood }

@legal(
    basis:         .public_data,
    purpose:       "nutrition gap-fill for grocery comparison",
    personal_data: false,
    jurisdiction:  [.us],
    retain_for:    365.days,
    robots_txt:    .respect,
    rate_limit:    .per_second(1)
)
fn fill_nutrition_gaps(limit: u32) -> Result<u32> {
    let api_key = tallow.env.get("USDA_KEY") ?? bail "missing USDA_KEY"
    let gaps = db_query_canonicals_missing_nutrition(limit)?

    let pool = IPPool { size: 4, rotation: .none }
    var filled: u32 = 0

    let results = pool.map_ratelimited(gaps, rate: 1.per_second) { c ->
        let url = "{USDA_BASE}?query={url_encode(c.canonical_name)}&api_key={api_key}&pageSize=1"
        let resp = fetch(url, timeout: 10.seconds)?
        if resp.status != 200 { bail "usda {resp.status}" }
        let parsed = resp.json::<FdcResponse>()?
        if parsed.foods.len == 0 { bail "no match" }
        let top = parsed.foods[0]
        let nutrition = nutrients_to_map(top.foodNutrients)
        (c.canonical_id, nutrition)
    }

    for r in results.filter_ok() {
        let (cid, nutrition) = r
        db_upsert_canonical_nutrition_by_id(cid, nutrition, "usda_fdc")?
        filled = filled + 1
    }
    Ok(filled)
}

fn nutrients_to_map(ns: []FdcNutrient) -> Map<String, f64> {
    var m: Map<String, f64> = Map.new()
    for n in ns { m.set(n.nutrientName.lower(), n.value) }
    m
}
