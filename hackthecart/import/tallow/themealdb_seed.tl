// hackthecart/import/tallow/themealdb_seed.tl
//
// Warm-start the recipe database with ~300 recipes from TheMealDB
// (free API, no signup, test key "1"). Run once during initial data
// bootstrap before the Common Crawl harvester populates the bulk.
//
// TheMealDB API: https://www.themealdb.com/api/json/v1/1/
// License: CC-style with attribution
// Coverage: ~300 recipes, international cuisine, good Tex-Mex coverage

import tallow.http
import tallow.db
import tallow.log
import tallow.json
import tallow.time

const API_BASE: String = "https://www.themealdb.com/api/json/v1/1"

struct MealDBMeal {
    id:           String,
    name:         String,
    category:     String,
    area:         String,
    instructions: String,
    thumbnail:    String,
    youtube:      String?,
    source:       String?,
    tags:         String?,
    ingredients:  []MealIngredient
}

struct MealIngredient {
    name:    String,
    measure: String
}

// All cuisine areas in TheMealDB to enumerate
const AREAS: []String = [
    "American", "British", "Canadian", "Chinese", "Croatian",
    "Dutch", "Egyptian", "Filipino", "French", "Greek",
    "Indian", "Irish", "Italian", "Jamaican", "Japanese",
    "Kenyan", "Malaysian", "Mexican", "Moroccan", "Polish",
    "Portuguese", "Russian", "Spanish", "Thai", "Tunisian",
    "Turkish", "Vietnamese"
]

// All categories
const CATEGORIES: []String = [
    "Beef", "Breakfast", "Chicken", "Dessert", "Goat",
    "Lamb", "Miscellaneous", "Pasta", "Pork", "Seafood",
    "Side", "Starter", "Vegan", "Vegetarian"
]

@legal(
    basis:         .public_data,
    purpose:       "recipe database seeding from public API for grocery basket optimization",
    personal_data: false,
    jurisdiction:  [.us],
    retain_for:    365.days,
    robots_txt:    .respect,
    rate_limit:    1.per_second
)
fn seed_from_themealdb() -> Result<u32> {
    tallow.log.info("TheMealDB seed starting")
    var total_imported: u32 = 0
    var seen_ids: Set<String> = {}

    // Enumerate by area (cuisine)
    for area in AREAS {
        let meals = fetch_by_area(area)?
        for meal in meals {
            if seen_ids.contains(meal.id) { continue }
            seen_ids.insert(meal.id)

            let full = fetch_meal_detail(meal.id)?
            if full != None {
                db_upsert_recipe(full.unwrap())?
                total_imported = total_imported + 1
            }
        }
        tallow.time.sleep(500.ms) // polite rate limit
    }

    // Also enumerate by category to catch any missed
    for cat in CATEGORIES {
        let meals = fetch_by_category(cat)?
        for meal in meals {
            if seen_ids.contains(meal.id) { continue }
            seen_ids.insert(meal.id)

            let full = fetch_meal_detail(meal.id)?
            if full != None {
                db_upsert_recipe(full.unwrap())?
                total_imported = total_imported + 1
            }
        }
        tallow.time.sleep(500.ms)
    }

    tallow.log.info("TheMealDB seed complete: {total_imported} recipes imported")
    Ok(total_imported)
}

fn fetch_by_area(area: String) -> Result<[]MealDBMeal> {
    let url = "{API_BASE}/filter.php?a={area}"
    let resp = tallow.http.get(url)?
    if resp.status != 200 { return Ok([]) }
    let data = tallow.json.parse(resp.text())?
    let meals = data["meals"]
    if meals == None { return Ok([]) }
    Ok(meals.as_array().map { m ->
        MealDBMeal {
            id: m["idMeal"].as_str().unwrap_or(""),
            name: m["strMeal"].as_str().unwrap_or(""),
            category: "", area: area, instructions: "",
            thumbnail: m["strMealThumb"].as_str().unwrap_or(""),
            youtube: None, source: None, tags: None,
            ingredients: []
        }
    })
}

fn fetch_by_category(cat: String) -> Result<[]MealDBMeal> {
    let url = "{API_BASE}/filter.php?c={cat}"
    let resp = tallow.http.get(url)?
    if resp.status != 200 { return Ok([]) }
    let data = tallow.json.parse(resp.text())?
    let meals = data["meals"]
    if meals == None { return Ok([]) }
    Ok(meals.as_array().map { m ->
        MealDBMeal {
            id: m["idMeal"].as_str().unwrap_or(""),
            name: m["strMeal"].as_str().unwrap_or(""),
            category: cat, area: "", instructions: "",
            thumbnail: m["strMealThumb"].as_str().unwrap_or(""),
            youtube: None, source: None, tags: None,
            ingredients: []
        }
    })
}

fn fetch_meal_detail(id: String) -> Result<MealDBMeal?> {
    let url = "{API_BASE}/lookup.php?i={id}"
    let resp = tallow.http.get(url)?
    if resp.status != 200 { return Ok(None) }
    let data = tallow.json.parse(resp.text())?
    let meals = data["meals"]
    if meals == None { return Ok(None) }
    let m = meals[0]

    // Extract up to 20 ingredients (TheMealDB format: strIngredient1..20)
    var ingredients: []MealIngredient = []
    for i in 1..21 {
        let ing_key = "strIngredient{i}"
        let msr_key = "strMeasure{i}"
        let ing = m[ing_key].as_str().unwrap_or("").trim()
        let msr = m[msr_key].as_str().unwrap_or("").trim()
        if ing.len > 0 {
            ingredients.push(MealIngredient { name: ing, measure: msr })
        }
    }

    Ok(Some(MealDBMeal {
        id:           m["idMeal"].as_str().unwrap_or(""),
        name:         m["strMeal"].as_str().unwrap_or(""),
        category:     m["strCategory"].as_str().unwrap_or(""),
        area:         m["strArea"].as_str().unwrap_or(""),
        instructions: m["strInstructions"].as_str().unwrap_or(""),
        thumbnail:    m["strMealThumb"].as_str().unwrap_or(""),
        youtube:      m["strYoutube"].as_str().map { s -> if s.len > 0 { Some(s) } else { None } }.unwrap_or(None),
        source:       m["strSource"].as_str().map { s -> if s.len > 0 { Some(s) } else { None } }.unwrap_or(None),
        tags:         m["strTags"].as_str().map { s -> if s.len > 0 { Some(s) } else { None } }.unwrap_or(None),
        ingredients:  ingredients
    }))
}

fn db_upsert_recipe(meal: MealDBMeal) -> Result<()> {
    let ingredients_json = tallow.json.stringify(
        meal.ingredients.map { ing ->
            { "name": ing.name, "quantity": ing.measure, "original": "{ing.measure} {ing.name}" }
        }
    )

    let tags_array = meal.tags
        .map { t -> t.split(",").map { s -> s.trim() }.filter { s -> s.len > 0 } }
        .unwrap_or([])

    tallow.db.execute(
        "INSERT INTO recipes
         (external_id, source, title, cuisine, category, instructions,
          ingredients, image_url, video_url, source_url, tags, imported_at)
         VALUES ($1, 'themealdb', $2, $3, $4, $5, $6::JSONB, $7, $8, $9, $10, NOW())
         ON CONFLICT (source, external_id) DO UPDATE SET
           title = EXCLUDED.title,
           ingredients = EXCLUDED.ingredients,
           image_url = EXCLUDED.image_url,
           imported_at = NOW()",
        [meal.id, meal.name, meal.area, meal.category,
         meal.instructions, ingredients_json, meal.thumbnail,
         meal.youtube, meal.source, tags_array]
    )?
    Ok(())
}

fn main() -> Result<()> {
    tallow.log.info("=== TheMealDB Recipe Seed ===")
    let count = seed_from_themealdb()?
    tallow.log.info("=== Done: {count} recipes seeded ===")
    Ok(())
}
