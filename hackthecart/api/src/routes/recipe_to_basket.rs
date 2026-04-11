//! POST /api/v1/recipe-to-basket
//!
//! Accepts a recipe URL, delegates parsing to the Tallow `RecipeParser`
//! dispatch layer (stubbed here until the FFI bridge lands), resolves each
//! ingredient to a canonical equivalence group via the `ingredient_synonym`
//! table, then calls the cross-store basket optimizer to compute the cheapest
//! basket and returns per-store baskets plus the overall cheapest total.
//!
//! NOTE: The plan spec (docs/superpowers/plans/2026-04-06-hackthecart-search-engine.md
//! lines 3978-4128) references `state.tallow_dispatch`, `state.pg`, and
//! `state.basket_optimizer` which do not yet exist on `AppState`. This route
//! is written against the actual `AppState` surface (`state.pool`,
//! `state.basket`) and keeps the public request/response schema identical so
//! the contract is stable when the real dispatch bridge is wired in.

use std::sync::Arc;

use axum::extract::State;
use axum::Json;
use serde::{Deserialize, Serialize};

use crate::error::ApiError;
use crate::models::{Ingredient, Recipe};
use crate::state::AppState;


#[derive(Debug, Deserialize)]
pub struct R2bRequest {
    /// Recipe URL (TikTok, YouTube, allrecipes, any blog with schema.org Recipe).
    pub url: Option<String>,
    /// Raw ingredient text (alternative to URL — for copy-paste from a friend).
    pub ingredients_text: Option<String>,
    /// Optional ZIP for basket optimization; defaults to "77406" (Houston).
    #[serde(default)]
    pub zip: Option<String>,
    /// Servings multiplier (e.g., original recipe is 4, user wants 6 → 1.5).
    #[serde(default = "default_servings_multiplier")]
    pub servings_multiplier: f64,
}

fn default_servings_multiplier() -> f64 {
    1.0
}

#[derive(Debug, Serialize)]
pub struct R2bResponse {
    pub recipe_url: String,
    pub recipe_title: String,
    pub ingredients: Vec<ResolvedIngredient>,
    pub baskets: Vec<Basket>,
    pub cheapest_total_cents: i64,
}

#[derive(Debug, Serialize)]
pub struct ResolvedIngredient {
    pub raw_text: String,
    pub equivalence_group_id: Option<String>,
    pub canonical_name: Option<String>,
    pub qty: f64,
    pub unit: String,
    /// Per-ingredient price in cents (backfilled from basket optimization).
    /// `None` if the ingredient wasn't matched to any product.
    pub price_cents: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct Basket {
    pub store_id: String,
    pub store_name: String,
    pub total_cents: i64,
    pub line_items: Vec<LineItem>,
    /// How many of the requested ingredients were matched at this store.
    pub items_available: usize,
}

#[derive(Debug, Serialize)]
pub struct LineItem {
    pub equivalence_group_id: String,
    pub name: String,
    pub price_cents: i64,
    pub qty: f64,
}

/// Intermediate shape produced by the Tallow `RecipeParser` dispatch.
/// Kept local until the FFI bridge publishes a shared type.
struct ParsedRecipe {
    title: String,
    ingredients: Vec<ParsedIngredient>,
}

struct ParsedIngredient {
    text: String,
    qty: f64,
    unit: String,
}

/// Fetch the recipe URL and extract structured data.
///
/// Strategy (ordered by reliability):
/// 1. Pinterest URLs → follow redirect to source blog → JSON-LD
/// 2. TikTok URLs → oEmbed API for caption text → parse ingredients
/// 3. YouTube URLs → fetch description via page → parse ingredients
/// 4. Recipe blogs (631+ sites) → schema.org JSON-LD extraction
/// 5. Heuristic fallback → heading + list extraction from HTML
async fn fetch_and_parse_recipe(url: &str) -> Result<ParsedRecipe, String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
        .redirect(reqwest::redirect::Policy::limited(5))
        .build()
        .map_err(|e| format!("http client: {}", e))?;

    // ===== Pinterest: follow redirect to source blog, then JSON-LD =====
    if url.contains("pinterest.com") || url.contains("pin.it") {
        // Pinterest pins link to the original recipe blog. Follow the redirect
        // chain to get the actual URL, then extract JSON-LD from the blog.
        let resp = client.get(url).send().await
            .map_err(|e| format!("pinterest redirect: {}", e))?;
        let final_url = resp.url().as_str();
        if final_url != url && !final_url.contains("pinterest.com") {
            // Successfully redirected to source blog — recurse with the real URL
            return Box::pin(fetch_and_parse_recipe(final_url)).await;
        }
        // If still on Pinterest, fall through to HTML extraction
    }

    // ===== TikTok: oEmbed API for caption text =====
    if url.contains("tiktok.com") {
        let oembed_url = format!(
            "https://www.tiktok.com/oembed?url={}",
            urlencoding::encode(url)
        );
        if let Ok(resp) = client.get(&oembed_url).send().await {
            if resp.status().is_success() {
                if let Ok(json) = resp.json::<serde_json::Value>().await {
                    let title = json.get("title")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    if !title.is_empty() {
                        // Parse the caption text as ingredient lines
                        let ingredients: Vec<ParsedIngredient> = title
                            .lines()
                            .chain(title.split("•").skip(1))
                            .chain(title.split("-").filter(|s| {
                                s.trim().chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false)
                            }))
                            .map(|line| line.trim())
                            .filter(|line| !line.is_empty() && line.len() > 2)
                            .map(|line| parse_single_ingredient(line))
                            .collect();

                        if ingredients.len() >= 2 {
                            return Ok(ParsedRecipe {
                                title: title.lines().next().unwrap_or("TikTok Recipe").to_string(),
                                ingredients,
                            });
                        }
                    }
                }
            }
        }
        // If oEmbed failed or returned too few ingredients, fall through to HTML
    }

    // ===== YouTube: fetch page, extract description, parse ingredients =====
    if url.contains("youtube.com") || url.contains("youtu.be") {
        // Fetch the YouTube page HTML — the description is in a meta tag
        // and also in the initial page data JSON
        let resp = client.get(url).send().await
            .map_err(|e| format!("youtube fetch: {}", e))?;
        if resp.status().is_success() {
            let html = resp.text().await
                .map_err(|e| format!("youtube read: {}", e))?;

            // Try to extract description from meta tag
            let desc = extract_meta_content(&html, "description")
                .or_else(|| extract_meta_content(&html, "og:description"))
                .unwrap_or_default();

            // Try to extract title
            let title = extract_meta_content(&html, "og:title")
                .or_else(|| extract_meta_content(&html, "title"))
                .unwrap_or_else(|| "YouTube Recipe".to_string());

            // Also try to find ytInitialData JSON with full description
            let full_desc = extract_youtube_description(&html).unwrap_or(desc);

            // Parse ingredient-like lines from the description
            let ingredients: Vec<ParsedIngredient> = full_desc
                .lines()
                .map(|line| line.trim().trim_start_matches(['•', '-', '*', '–', '—']))
                .map(|line| line.trim())
                .filter(|line| !line.is_empty() && line.len() > 2)
                .filter(|line| {
                    // Keep lines that look like ingredients (start with number/fraction
                    // or contain common unit words)
                    let lower = line.to_lowercase();
                    line.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false)
                        || lower.contains("cup") || lower.contains("tbsp") || lower.contains("tsp")
                        || lower.contains("oz") || lower.contains("lb") || lower.contains("can")
                        || lower.contains("clove") || lower.contains("bunch")
                })
                .map(|line| parse_single_ingredient(line))
                .collect();

            if ingredients.len() >= 3 {
                return Ok(ParsedRecipe { title, ingredients });
            }
            // If description didn't have enough ingredients, fall through
            // to try JSON-LD (some YouTube pages embed schema.org)
            if let Some(recipe) = extract_jsonld_recipe(&html) {
                return Ok(recipe);
            }
        }
        return Err("YouTube video description didn't contain enough ingredients. Try pasting the ingredients manually.".to_string());
    }

    // ===== Default: fetch HTML + schema.org JSON-LD (631+ recipe sites) =====
    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("fetch failed: {}", e))?;

    if !resp.status().is_success() {
        return Err(format!("fetch returned {}", resp.status()));
    }

    let html = resp
        .text()
        .await
        .map_err(|e| format!("read body: {}", e))?;

    if let Some(recipe) = extract_jsonld_recipe(&html) {
        return Ok(recipe);
    }

    if let Some(recipe) = extract_heuristic_recipe(&html, url) {
        return Ok(recipe);
    }

    Err(format!(
        "no recipe found at {} (tried JSON-LD + heuristic)",
        url
    ))
}

/// Extract Recipe from schema.org JSON-LD embedded in HTML.
fn extract_jsonld_recipe(html: &str) -> Option<ParsedRecipe> {
    // Find all <script type="application/ld+json"> blocks
    let mut cursor = 0;
    while let Some(start) = html[cursor..].find("application/ld+json") {
        let abs_start = cursor + start;
        // Find the > that closes this <script> tag
        let tag_close = html[abs_start..].find('>')?;
        let content_start = abs_start + tag_close + 1;
        let rest = &html[content_start..];
        let end = rest.find("</script>")?;
        let body = rest[..end].trim();

        if let Ok(json) = serde_json::from_str::<serde_json::Value>(body) {
            if let Some(recipe) = parse_recipe_json(&json) {
                return Some(recipe);
            }
            // Check @graph array (WordPress/Yoast pattern)
            if let Some(graph) = json.get("@graph").and_then(|g| g.as_array()) {
                for item in graph {
                    if let Some(recipe) = parse_recipe_json(item) {
                        return Some(recipe);
                    }
                }
            }
            // Check array of objects
            if let Some(arr) = json.as_array() {
                for item in arr {
                    if let Some(recipe) = parse_recipe_json(item) {
                        return Some(recipe);
                    }
                }
            }
        }

        cursor = content_start + end;
    }
    None
}

fn parse_recipe_json(json: &serde_json::Value) -> Option<ParsedRecipe> {
    let type_val = json.get("@type")?;
    let is_recipe = if let Some(s) = type_val.as_str() {
        s == "Recipe"
    } else if let Some(arr) = type_val.as_array() {
        arr.iter().any(|v| v.as_str() == Some("Recipe"))
    } else {
        false
    };
    if !is_recipe {
        return None;
    }

    let title = json
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("Untitled Recipe")
        .to_string();

    let raw_ingredients: Vec<String> = json
        .get("recipeIngredient")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();

    if raw_ingredients.is_empty() {
        return None;
    }

    let ingredients: Vec<ParsedIngredient> = raw_ingredients
        .iter()
        .map(|raw| parse_single_ingredient(raw))
        .collect();

    Some(ParsedRecipe {
        title,
        ingredients,
    })
}

/// Strip cost annotations like "($0.20)" or "($5.47)" from ingredient text.
fn strip_cost_annotations(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    let mut i = 0;
    let bytes = s.as_bytes();
    while i < bytes.len() {
        if bytes[i] == b'(' && i + 1 < bytes.len() && bytes[i + 1] == b'$' {
            // Skip until closing paren
            if let Some(close) = s[i..].find(')') {
                i += close + 1;
                continue;
            }
        }
        result.push(bytes[i] as char);
        i += 1;
    }
    // Collapse multiple spaces
    let trimmed = result.split_whitespace().collect::<Vec<_>>().join(" ");
    trimmed
}

/// Parse a single ingredient line like "2 cups all-purpose flour, sifted"
fn parse_single_ingredient(raw: &str) -> ParsedIngredient {
    // Strip inline cost annotations like "($0.20)" that some recipe sites embed.
    let text = strip_cost_annotations(raw.trim());
    let (main, _prep) = match text.find(',') {
        Some(i) => (text[..i].trim().to_string(), Some(text[i + 1..].trim().to_string())),
        None => (text.clone(), None),
    };

    let tokens: Vec<&str> = main.split_whitespace().collect();
    let mut idx = 0;

    // Parse quantity (handles "2", "1/2", "1 1/2")
    let mut qty = 0.0f64;
    let mut found_qty = false;
    while idx < tokens.len() {
        let t = tokens[idx];
        if let Ok(n) = t.parse::<f64>() {
            qty += n;
            found_qty = true;
            idx += 1;
        } else if t.contains('/') {
            let parts: Vec<&str> = t.split('/').collect();
            if parts.len() == 2 {
                if let (Ok(num), Ok(den)) = (parts[0].parse::<f64>(), parts[1].parse::<f64>()) {
                    if den != 0.0 {
                        qty += num / den;
                        found_qty = true;
                    }
                }
            }
            idx += 1;
        } else {
            break;
        }
    }
    if !found_qty {
        qty = 1.0;
    }

    // Parse unit
    let units = [
        "cup", "cups", "tablespoon", "tablespoons", "tbsp", "teaspoon", "teaspoons", "tsp",
        "ounce", "ounces", "oz", "pound", "pounds", "lb", "lbs", "gram", "grams", "g",
        "can", "cans", "clove", "cloves", "bunch", "head", "stick", "sticks",
        "package", "pkg", "slice", "slices", "pinch", "dash",
    ];
    let unit = if idx < tokens.len() {
        let t = tokens[idx].to_lowercase();
        let t_clean = t.trim_end_matches('.');
        if units.contains(&t_clean) {
            idx += 1;
            t_clean.to_string()
        } else {
            String::new()
        }
    } else {
        String::new()
    };

    // Rest is the ingredient name
    let _item = tokens[idx..].join(" ");

    ParsedIngredient {
        text,
        qty,
        unit,
    }
}

/// Heuristic fallback: find ingredient lists in HTML without schema.org markup
fn extract_heuristic_recipe(html: &str, url: &str) -> Option<ParsedRecipe> {
    // Look for patterns like "Ingredients" heading followed by <li> items
    let lower = html.to_lowercase();
    let idx = lower.find("ingredient")?;

    // Find the next <ul> or <ol> after "ingredient"
    let after = &html[idx..];
    let list_start = after.find("<ul").or_else(|| after.find("<ol"))?;
    let list_html = &after[list_start..];
    let list_end = list_html.find("</ul>").or_else(|| list_html.find("</ol>"))?;
    let list_body = &list_html[..list_end];

    // Extract <li> contents
    let mut ingredients = Vec::new();
    let mut li_cursor = 0;
    while let Some(li_start) = list_body[li_cursor..].find("<li") {
        let abs = li_cursor + li_start;
        let content_start = list_body[abs..].find('>')? + abs + 1;
        let content_end = list_body[content_start..].find("</li>")? + content_start;
        let raw = strip_html_tags(&list_body[content_start..content_end]).trim().to_string();
        if !raw.is_empty() {
            ingredients.push(parse_single_ingredient(&raw));
        }
        li_cursor = content_end;
    }

    if ingredients.len() >= 2 {
        let title = url
            .split("://")
            .nth(1)
            .and_then(|rest| rest.split('/').last())
            .unwrap_or("Recipe")
            .replace('-', " ")
            .replace('_', " ");
        Some(ParsedRecipe {
            title,
            ingredients,
        })
    } else {
        None
    }
}

fn strip_html_tags(html: &str) -> String {
    let mut result = String::with_capacity(html.len());
    let mut in_tag = false;
    for ch in html.chars() {
        if ch == '<' {
            in_tag = true;
        } else if ch == '>' {
            in_tag = false;
        } else if !in_tag {
            result.push(ch);
        }
    }
    result
}

/// Extract content from a <meta> tag by name or property.
fn extract_meta_content(html: &str, attr_value: &str) -> Option<String> {
    // Match: <meta name="description" content="..."> or <meta property="og:title" content="...">
    let lower = html.to_lowercase();
    let needle = attr_value.to_lowercase();

    let mut cursor = 0;
    while let Some(pos) = lower[cursor..].find("<meta") {
        let abs = cursor + pos;
        let tag_end = html[abs..].find('>')? + abs;
        let tag = &html[abs..=tag_end];
        let tag_lower = tag.to_lowercase();

        if tag_lower.contains(&needle) {
            // Extract content="..." value
            if let Some(content_start) = tag_lower.find("content=\"") {
                let val_start = content_start + 9;
                let val_end = tag[val_start..].find('"')? + val_start;
                let content = &tag[val_start..val_end];
                if !content.is_empty() {
                    return Some(html_decode(content));
                }
            }
        }
        cursor = tag_end;
    }
    None
}

/// Try to extract full YouTube video description from ytInitialData JSON.
fn extract_youtube_description(html: &str) -> Option<String> {
    // YouTube embeds video data in a JSON blob: var ytInitialData = {...};
    // The description lives deep in the structure but we can search for
    // "attributedDescriptionBodyText" or "description":{"simpleText":"..."}
    let marker = "\"description\":{\"simpleText\":\"";
    if let Some(start) = html.find(marker) {
        let val_start = start + marker.len();
        let rest = &html[val_start..];
        if let Some(end) = rest.find("\"}") {
            let desc = &rest[..end];
            // Unescape JSON string
            let unescaped = desc.replace("\\n", "\n").replace("\\\"", "\"").replace("\\\\", "\\");
            return Some(unescaped);
        }
    }

    // Fallback: try "attributedDescriptionBodyText":{"content":"..."}
    let marker2 = "\"attributedDescriptionBodyText\":{\"content\":\"";
    if let Some(start) = html.find(marker2) {
        let val_start = start + marker2.len();
        let rest = &html[val_start..];
        if let Some(end) = rest.find("\",\"") {
            let desc = &rest[..end];
            let unescaped = desc.replace("\\n", "\n").replace("\\\"", "\"").replace("\\\\", "\\");
            return Some(unescaped);
        }
    }

    None
}

/// Decode basic HTML entities.
fn html_decode(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        .replace("&apos;", "'")
}

/// Parse raw ingredient text lines (for manual input / copy-paste).
fn parse_text_ingredients(text: &str) -> ParsedRecipe {
    let ingredients: Vec<ParsedIngredient> = text
        .lines()
        .map(|line| line.trim())
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| parse_single_ingredient(line))
        .collect();

    ParsedRecipe {
        title: "My Recipe".to_string(),
        ingredients,
    }
}

pub async fn recipe_to_basket(
    State(state): State<Arc<AppState>>,
    Json(req): Json<R2bRequest>,
) -> Result<Json<R2bResponse>, ApiError> {
    // Must provide either URL or ingredients_text
    if req.url.is_none() && req.ingredients_text.is_none() {
        return Err(ApiError::BadRequest(
            "provide either 'url' or 'ingredients_text'".into(),
        ));
    }

    // Parse the recipe from URL or raw text
    let parsed = if let Some(raw_url) = &req.url {
        // Auto-prepend https:// if the user pasted a bare domain
        let url = if !raw_url.starts_with("http://") && !raw_url.starts_with("https://") {
            format!("https://{}", raw_url)
        } else {
            raw_url.clone()
        };
        fetch_and_parse_recipe(&url)
            .await
            .map_err(|e| {
                if e.contains("403") || e.contains("401") || e.contains("blocked") {
                    ApiError::BadRequest(format!("Could not access recipe at this URL. Try pasting the ingredients manually instead. ({})", e))
                } else {
                    ApiError::Internal(anyhow::anyhow!("recipe parse: {}", e))
                }
            })?
    } else {
        parse_text_ingredients(req.ingredients_text.as_deref().unwrap_or(""))
    };

    // Apply servings multiplier to quantities
    let multiplier = req.servings_multiplier;

    // Resolve each ingredient to a canonical product via the `synonym` table
    // (migration 21_synonyms.sql). The synonym table maps surface_form →
    // canonical_id. We extract the ingredient item name, fuzzy-match against
    // surface_form, and join to canonical_product for the display name.
    let mut resolved: Vec<ResolvedIngredient> = Vec::with_capacity(parsed.ingredients.len());
    for ing in &parsed.ingredients {
        // Extract the item name (strip quantity/unit from raw text)
        // Re-parse to get just the ingredient name without qty/unit
        let _temp = parse_single_ingredient(&ing.text);
        let search_term = {
            // The item portion is everything after qty+unit in the parsed text
            let raw = ing.text.trim();
            let tokens: Vec<&str> = raw.split_whitespace().collect();
            // Skip numeric tokens + unit token to get the item
            let mut skip = 0;
            for t in &tokens {
                if t.parse::<f64>().is_ok() || t.contains('/') { skip += 1; continue; }
                let lower = t.to_lowercase();
                let clean = lower.trim_end_matches('.');
                if ["cup","cups","tbsp","tsp","oz","lb","lbs","can","cans","clove","cloves",
                    "bunch","head","stick","sticks","package","pkg","slice","slices","pinch","dash",
                    "tablespoon","tablespoons","teaspoon","teaspoons","ounce","ounces","pound","pounds",
                    "gram","grams","g"].contains(&clean) {
                    skip += 1;
                    continue;
                }
                break;
            }
            tokens[skip..].join(" ")
        };

        let row: Option<(String, String)> = if let Some(pool) = state.pool.as_ref() {
            // Query the actual synonym table (21_synonyms.sql):
            //   synonym(canonical_id, locale, surface_form, region_tag, source)
            // Join to canonical_product for the display name.
            sqlx::query_as(
                "SELECT s.canonical_id, COALESCE(cp.name, s.surface_form) AS display_name \
                 FROM synonym s \
                 LEFT JOIN canonical_products cp ON cp.id::text = s.canonical_id \
                 WHERE lower(s.surface_form) = lower($1) \
                 LIMIT 1",
            )
            .bind(&search_term)
            .fetch_optional(pool)
            .await
            .ok()
            .flatten()
        } else {
            None
        };

        // If exact match fails, try fuzzy match via trigram similarity
        let row = if row.is_none() {
            if let Some(pool) = state.pool.as_ref() {
                sqlx::query_as(
                    "SELECT s.canonical_id, COALESCE(cp.name, s.surface_form) AS display_name \
                     FROM synonym s \
                     LEFT JOIN canonical_products cp ON cp.id::text = s.canonical_id \
                     WHERE similarity(lower(s.surface_form), lower($1)) > 0.3 \
                     ORDER BY similarity(lower(s.surface_form), lower($1)) DESC \
                     LIMIT 1",
                )
                .bind(&search_term)
                .fetch_optional(pool)
                .await
                .ok()
                .flatten()
            } else {
                None
            }
        } else {
            row
        };

        resolved.push(ResolvedIngredient {
            raw_text: ing.text.clone(),
            equivalence_group_id: row.as_ref().map(|r| r.0.clone()),
            canonical_name: row.as_ref().map(|r| r.1.clone()),
            qty: ing.qty * multiplier,
            unit: ing.unit.clone(),
            price_cents: None, // backfilled after basket optimization
        });
    }

    // Call the existing cross-store basket optimizer by constructing a Recipe
    // from the resolved ingredients. This goes through the `BasketOptimizer`
    // trait on `AppState` which is backed by `src/browser/basket_optimizer.rs`
    // in production wiring.
    let zip = req.zip.clone().unwrap_or_else(|| "77406".to_string());
    let recipe = Recipe {
        name: parsed.title.clone(),
        ingredients: resolved
            .iter()
            .map(|r| Ingredient {
                name: r.canonical_name.clone().unwrap_or_else(|| r.raw_text.clone()),
                quantity: r.qty,
                unit: r.unit.clone(),
            })
            .collect(),
        zip,
    };

    let out_baskets: Vec<Basket>;
    let mut cheapest_total_cents: i64;
    if recipe.ingredients.is_empty() {
        out_baskets = Vec::new();
        cheapest_total_cents = 0;
    } else {
        let optimized = state
            .basket
            .optimize(&recipe, &recipe.zip)
            .await
            .map_err(ApiError::Internal)?;
        cheapest_total_cents = optimized.total_cents;

        let line_items: Vec<LineItem> = optimized
            .items
            .iter()
            .map(|it| LineItem {
                equivalence_group_id: it.product_id.clone(),
                name: it.name.clone(),
                price_cents: it.price_cents,
                qty: it.quantity,
            })
            .collect();

        let items_available = line_items.len();

        // Backfill per-ingredient prices from the basket line items.
        // Match by equivalence_group_id, canonical name, or raw text.
        for ri in &mut resolved {
            if let Some(ref eq_id) = ri.equivalence_group_id {
                if let Some(li) = optimized.items.iter().find(|it| &it.product_id == eq_id) {
                    ri.price_cents = Some(li.price_cents);
                    continue;
                }
            }
            // The name we sent to the optimizer is canonical_name || raw_text
            let sent_name = ri.canonical_name.as_deref().unwrap_or(&ri.raw_text).to_lowercase();
            if let Some(li) = optimized.items.iter().find(|it| it.name.to_lowercase() == sent_name) {
                ri.price_cents = Some(li.price_cents);
            }
        }

        // Resolve store display name from the stores table or fallback to ID
        let store_name = if let Some(pool) = state.pool.as_ref() {
            let row: Option<(String,)> = sqlx::query_as(
                "SELECT name FROM stores WHERE id = $1 LIMIT 1",
            )
            .bind(&optimized.store_id)
            .fetch_optional(pool)
            .await
            .ok()
            .flatten();
            row.map(|r| r.0).unwrap_or_else(|| prettify_store_id(&optimized.store_id))
        } else {
            prettify_store_id(&optimized.store_id)
        };

        // If optimizer found no matches, return empty basket with helpful message
        if optimized.store_id == "none" || optimized.total_cents == 0 {
            out_baskets = Vec::new();
            cheapest_total_cents = 0;
        } else {
            out_baskets = vec![Basket {
                store_id: optimized.store_id.clone(),
                store_name,
                total_cents: optimized.total_cents,
                line_items,
                items_available,
            }];
        }
    }

    let recipe_url = if let Some(raw) = &req.url {
        if !raw.starts_with("http://") && !raw.starts_with("https://") {
            format!("https://{}", raw)
        } else {
            raw.clone()
        }
    } else {
        String::new()
    };

    Ok(Json(R2bResponse {
        recipe_url,
        recipe_title: parsed.title,
        ingredients: resolved,
        baskets: out_baskets,
        cheapest_total_cents,
    }))
}

/// Turn a store_id like "kroger-houston-77406" into "Kroger Houston 77406".
fn prettify_store_id(id: &str) -> String {
    id.split(|c: char| c == '-' || c == '_')
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => {
                    let mut s = first.to_uppercase().to_string();
                    s.extend(chars);
                    s
                }
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}
