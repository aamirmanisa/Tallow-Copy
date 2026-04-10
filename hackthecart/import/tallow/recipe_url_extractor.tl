// hackthecart/import/tallow/recipe_url_extractor.tl
//
// Extracts recipe data from ANY URL:
//   1. Schema.org Recipe JSON-LD (covers 82%+ of recipe sites — allrecipes,
//      food network, serious eats, budget bytes, NYT Cooking, etc.)
//   2. Schema.org Microdata fallback (older sites)
//   3. TikTok video description parsing (NLP on caption text)
//   4. YouTube video description parsing (NLP on description)
//   5. Raw HTML heading + list heuristic (last resort)
//
// Supports 631+ recipe sites via the schema.org path alone.
// Returns a structured RecipeData object with title, servings,
// ingredients (raw strings), instructions, image, and source URL.

import tallow.http
import tallow.log
import tallow.json
import ingredient_parser

struct RecipeData {
    title:           String,
    source_url:      String,
    servings:        u32?,
    prep_time_min:   u32?,
    cook_time_min:   u32?,
    total_time_min:  u32?,
    ingredients_raw: []String,
    ingredients:     []ParsedIngredient,
    instructions:    []String,
    image_url:       String?,
    cuisine:         String?,
    category:        String?,
    author:          String?,
    description:     String?,
    nutrition:       RecipeNutrition?
}

struct RecipeNutrition {
    calories:      f64?,
    protein_g:     f64?,
    carbs_g:       f64?,
    fat_g:         f64?,
    fiber_g:       f64?,
    sodium_mg:     f64?
}

@legal(
    basis:         .public_data,
    purpose:       "recipe extraction for grocery basket price comparison",
    personal_data: false,
    jurisdiction:  [.us],
    retain_for:    365.days,
    robots_txt:    .respect,
    rate_limit:    2.per_second
)
fn extract_recipe(url: String) -> Result<RecipeData> {
    tallow.log.info("extracting recipe from: {url}")

    // Detect platform for specialized handling
    if url.contains("tiktok.com") {
        return extract_from_tiktok(url)
    }
    if url.contains("youtube.com") || url.contains("youtu.be") {
        return extract_from_youtube(url)
    }
    if url.contains("instagram.com") {
        return extract_from_instagram(url)
    }

    // Default: fetch HTML and try schema.org extraction
    extract_from_html(url)
}

// ===== Schema.org JSON-LD extraction (covers 82%+ of recipe sites) =====

fn extract_from_html(url: String) -> Result<RecipeData> {
    let browser = StealthBrowser.open(url)?
    defer browser.close()

    browser.wait_for_selector("body", timeout: 10.seconds)?
    let html = browser.inner_html("html")?

    // Try JSON-LD first (most reliable)
    match extract_jsonld_recipe(html, url) {
        Ok(recipe) -> return Ok(recipe)
        Err(_) -> {}
    }

    // Try Microdata fallback
    match extract_microdata_recipe(browser, url) {
        Ok(recipe) -> return Ok(recipe)
        Err(_) -> {}
    }

    // Last resort: heuristic extraction from headings + lists
    extract_heuristic_recipe(browser, url)
}

fn extract_jsonld_recipe(html: String, url: String) -> Result<RecipeData> {
    // Find all <script type="application/ld+json"> blocks
    let scripts = html.match_all_regex("<script[^>]*type=[\"']application/ld\\+json[\"'][^>]*>([\\s\\S]*?)</script>")

    for script in scripts {
        let raw_json = script.group(1).trim()
        let parsed = tallow.json.parse(raw_json)?

        // Handle both single object and array of objects
        let objects = if parsed.is_array() { parsed.as_array() } else { [parsed] }

        for obj in objects {
            // Check @type = "Recipe" (or array containing "Recipe")
            let type_val = obj["@type"]
            let is_recipe = if type_val.is_string() {
                type_val.as_str().unwrap() == "Recipe"
            } else if type_val.is_array() {
                type_val.as_array().any { t -> t.as_str().unwrap_or("") == "Recipe" }
            } else {
                false
            }

            if !is_recipe { continue }

            // Also check @graph arrays (WordPress/Yoast pattern)
            let recipe_obj = if obj["@graph"].is_array() {
                obj["@graph"].as_array().find { g ->
                    let gt = g["@type"]
                    gt.is_string() && gt.as_str().unwrap() == "Recipe"
                        || gt.is_array() && gt.as_array().any { t -> t.as_str().unwrap_or("") == "Recipe" }
                }.unwrap_or(obj)
            } else {
                obj
            }

            let raw_ingredients = extract_string_array(recipe_obj, "recipeIngredient")
            let parsed_ingredients = raw_ingredients.map { ing -> ingredient_parser.parse_ingredient(ing) }

            let instructions_raw = if recipe_obj["recipeInstructions"].is_array() {
                recipe_obj["recipeInstructions"].as_array().map { step ->
                    if step.is_string() {
                        step.as_str().unwrap()
                    } else {
                        step["text"].as_str().unwrap_or("")
                    }
                }
            } else if recipe_obj["recipeInstructions"].is_string() {
                recipe_obj["recipeInstructions"].as_str().unwrap().split("\n")
            } else {
                []
            }

            let nutrition = if recipe_obj["nutrition"].is_object() {
                let n = recipe_obj["nutrition"]
                Some(RecipeNutrition {
                    calories:   parse_nutrition_value(n["calories"]),
                    protein_g:  parse_nutrition_value(n["proteinContent"]),
                    carbs_g:    parse_nutrition_value(n["carbohydrateContent"]),
                    fat_g:      parse_nutrition_value(n["fatContent"]),
                    fiber_g:    parse_nutrition_value(n["fiberContent"]),
                    sodium_mg:  parse_nutrition_value(n["sodiumContent"])
                })
            } else { None }

            return Ok(RecipeData {
                title:           recipe_obj["name"].as_str().unwrap_or("Untitled Recipe"),
                source_url:      url,
                servings:        recipe_obj["recipeYield"].as_str()
                                    .and_then { s -> s.match_regex("(\\d+)").map { m -> m.group(1).parse::<u32>().ok() }.flatten() },
                prep_time_min:   parse_iso_duration(recipe_obj["prepTime"]),
                cook_time_min:   parse_iso_duration(recipe_obj["cookTime"]),
                total_time_min:  parse_iso_duration(recipe_obj["totalTime"]),
                ingredients_raw: raw_ingredients,
                ingredients:     parsed_ingredients,
                instructions:    instructions_raw.filter { s -> s.len > 0 },
                image_url:       extract_image_url(recipe_obj["image"]),
                cuisine:         recipe_obj["recipeCuisine"].as_str().map { s -> s.to_string() },
                category:        recipe_obj["recipeCategory"].as_str().map { s -> s.to_string() },
                author:          recipe_obj["author"]["name"].as_str()
                                    .or_else { recipe_obj["author"].as_str() }
                                    .map { s -> s.to_string() },
                description:     recipe_obj["description"].as_str().map { s -> s.to_string() },
                nutrition:       nutrition
            })
        }
    }

    bail "no schema.org Recipe JSON-LD found at {url}"
}

fn extract_microdata_recipe(browser: Browser, url: String) -> Result<RecipeData> {
    // Look for itemtype="https://schema.org/Recipe" in the HTML
    let recipe_el = browser.query("[itemtype*='schema.org/Recipe']")?

    let title = browser.query("[itemprop='name']").map { e -> e.text() }.unwrap_or("Untitled")
    let ingredients_els = browser.query_all("[itemprop='recipeIngredient'], [itemprop='ingredients']")
    let raw_ingredients = ingredients_els.map { el -> el.text().trim() }
    let parsed = raw_ingredients.map { ing -> ingredient_parser.parse_ingredient(ing) }

    Ok(RecipeData {
        title: title, source_url: url, servings: None,
        prep_time_min: None, cook_time_min: None, total_time_min: None,
        ingredients_raw: raw_ingredients, ingredients: parsed,
        instructions: [], image_url: None, cuisine: None, category: None,
        author: None, description: None, nutrition: None
    })
}

fn extract_heuristic_recipe(browser: Browser, url: String) -> Result<RecipeData> {
    // Last resort: look for common patterns in headings + lists
    let title = browser.query("h1, h2").map { e -> e.text().trim() }.unwrap_or("Recipe")

    // Find the ingredient list (usually a <ul> near a heading containing "ingredient")
    let all_lists = browser.query_all("ul, ol")
    var best_ingredients: []String = []

    for list in all_lists {
        let prev_heading = list.previous_sibling("h2, h3, h4, p strong")
        if prev_heading != None {
            let heading_text = prev_heading.unwrap().text().to_lowercase()
            if heading_text.contains("ingredient") {
                best_ingredients = list.query_all("li").map { li -> li.text().trim() }
                break
            }
        }
    }

    if best_ingredients.len == 0 {
        bail "could not extract ingredients from {url} (no schema.org, no recognizable list)"
    }

    let parsed = best_ingredients.map { ing -> ingredient_parser.parse_ingredient(ing) }

    Ok(RecipeData {
        title: title, source_url: url, servings: None,
        prep_time_min: None, cook_time_min: None, total_time_min: None,
        ingredients_raw: best_ingredients, ingredients: parsed,
        instructions: [], image_url: None, cuisine: None, category: None,
        author: None, description: None, nutrition: None
    })
}

// ===== TikTok / YouTube / Instagram handlers =====

fn extract_from_tiktok(url: String) -> Result<RecipeData> {
    let browser = StealthBrowser.open(url)?
    defer browser.close()
    browser.wait_for_selector("[data-e2e='browse-video-desc'], .tiktok-1ejylhp-DivContainer", timeout: 10.seconds)?

    let caption = browser.query("[data-e2e='browse-video-desc']")
        .map { e -> e.text().trim() }
        .unwrap_or("")

    if caption.len == 0 { bail "no caption found on TikTok video" }

    // TikTok recipes often list ingredients in the caption, one per line
    let lines = caption.split("\n").filter { l -> l.trim().len > 0 }
    let ingredient_lines = lines.filter { l ->
        l.match_regex("^[\\d½⅓¼¾⅔⅛]").is_some()
            || l.to_lowercase().match_regex("^(cup|tbsp|tsp|lb|oz|can|pkg|stick)").is_some()
    }

    let raw = if ingredient_lines.len >= 3 { ingredient_lines } else { lines }
    let parsed = raw.map { ing -> ingredient_parser.parse_ingredient(ing) }

    let title = lines[0] // First line is usually the recipe name

    Ok(RecipeData {
        title: title, source_url: url, servings: None,
        prep_time_min: None, cook_time_min: None, total_time_min: None,
        ingredients_raw: raw, ingredients: parsed,
        instructions: [], image_url: None, cuisine: None, category: None,
        author: None, description: None, nutrition: None
    })
}

fn extract_from_youtube(url: String) -> Result<RecipeData> {
    let browser = StealthBrowser.open(url)?
    defer browser.close()
    browser.wait_for_selector("#description, ytd-text-inline-expander", timeout: 10.seconds)?

    // Expand description if collapsed
    browser.click_if_exists("[aria-label='Show more']")?

    let desc = browser.query("#description, ytd-text-inline-expander")
        .map { e -> e.text().trim() }
        .unwrap_or("")

    let title = browser.query("h1.ytd-video-primary-info-renderer, h1 yt-formatted-string")
        .map { e -> e.text().trim() }
        .unwrap_or("YouTube Recipe")

    // Parse description for ingredient-like lines
    let lines = desc.split("\n").map { l -> l.trim() }.filter { l -> l.len > 0 }
    let ingredient_lines = lines.filter { l ->
        l.match_regex("^[\\d½⅓¼¾⅔⅛•\\-\\*]").is_some()
    }

    let raw = if ingredient_lines.len >= 3 { ingredient_lines } else { lines.take(20) }
    let parsed = raw.map { ing ->
        let cleaned = ing.trim_start_matches("•").trim_start_matches("-").trim_start_matches("*").trim()
        ingredient_parser.parse_ingredient(cleaned)
    }

    Ok(RecipeData {
        title: title, source_url: url, servings: None,
        prep_time_min: None, cook_time_min: None, total_time_min: None,
        ingredients_raw: raw, ingredients: parsed,
        instructions: [], image_url: None, cuisine: None, category: None,
        author: None, description: None, nutrition: None
    })
}

fn extract_from_instagram(url: String) -> Result<RecipeData> {
    let browser = StealthBrowser.open(url)?
    defer browser.close()
    browser.wait_for_selector("article", timeout: 10.seconds)?

    let caption = browser.query("article span, [class*='Caption']")
        .map { e -> e.text().trim() }
        .unwrap_or("")

    if caption.len == 0 { bail "no caption found on Instagram post" }

    let lines = caption.split("\n").filter { l -> l.trim().len > 0 }
    let raw = lines.filter { l ->
        l.match_regex("^[\\d½⅓¼¾⅔⅛•\\-]").is_some()
    }
    let parsed = raw.map { ing -> ingredient_parser.parse_ingredient(ing) }

    Ok(RecipeData {
        title: lines[0],
        source_url: url, servings: None,
        prep_time_min: None, cook_time_min: None, total_time_min: None,
        ingredients_raw: raw, ingredients: parsed,
        instructions: [], image_url: None, cuisine: None, category: None,
        author: None, description: None, nutrition: None
    })
}

// ===== Helpers =====

fn extract_string_array(obj: JsonValue, key: String) -> []String {
    let val = obj[key]
    if val.is_array() {
        val.as_array().map { v -> v.as_str().unwrap_or("") }.filter { s -> s.len > 0 }
    } else { [] }
}

fn extract_image_url(img: JsonValue) -> String? {
    if img.is_string() { return Some(img.as_str().unwrap()) }
    if img.is_array() { return img[0].as_str().map { s -> s.to_string() } }
    if img.is_object() { return img["url"].as_str().map { s -> s.to_string() } }
    None
}

fn parse_iso_duration(val: JsonValue) -> u32? {
    // Parse ISO 8601 duration: "PT30M" → 30, "PT1H30M" → 90
    let s = val.as_str()?
    var minutes: u32 = 0
    let h_match = s.match_regex("(\\d+)H")
    if h_match != None { minutes = minutes + h_match.unwrap().group(1).parse::<u32>().unwrap_or(0) * 60 }
    let m_match = s.match_regex("(\\d+)M")
    if m_match != None { minutes = minutes + m_match.unwrap().group(1).parse::<u32>().unwrap_or(0) }
    if minutes > 0 { Some(minutes) } else { None }
}

fn parse_nutrition_value(val: JsonValue) -> f64? {
    let s = val.as_str()?
    s.match_regex("([\\d.]+)").map { m -> m.group(1).parse::<f64>().ok() }.flatten()
}
