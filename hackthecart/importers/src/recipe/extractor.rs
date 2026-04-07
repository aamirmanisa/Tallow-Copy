//! Schema.org Recipe extraction from JSON-LD blobs.
//!
//! Handles the structural variation found across AllRecipes, NYT Cooking,
//! Food Network, Serious Eats, BBC Good Food, Bon Appetit, Epicurious,
//! Budget Bytes, Smitten Kitchen, and Simply Recipes.

use serde_json::Value;
use url::Url;

#[derive(Debug, Clone, Default)]
pub struct ExtractedRecipe {
    pub name: String,
    pub description: Option<String>,
    pub ingredients: Vec<RawIngredient>,
    pub instructions: Vec<String>,
    pub prep_time_minutes: Option<i32>,
    pub cook_time_minutes: Option<i32>,
    pub total_time_minutes: Option<i32>,
    pub servings: Option<i32>,
    pub nutrition: Option<NutritionInfo>,
    pub image_url: Option<String>,
    pub source_url: String,
    pub source_domain: String,
    pub cuisine: Option<String>,
    pub category: Option<String>,
    pub keywords: Vec<String>,
    pub rating_value: Option<f64>,
    pub rating_count: Option<i64>,
}

#[derive(Debug, Clone, Default)]
pub struct RawIngredient {
    pub raw_text: String,
    pub quantity: Option<f64>,
    pub unit: Option<String>,
    pub item: String,
}

#[derive(Debug, Clone, Default)]
pub struct NutritionInfo {
    pub calories: Option<f64>,
    pub protein_g: Option<f64>,
    pub carbs_g: Option<f64>,
    pub fat_g: Option<f64>,
    pub fiber_g: Option<f64>,
    pub sugar_g: Option<f64>,
    pub sodium_mg: Option<f64>,
}

pub struct RecipeExtractor;

impl RecipeExtractor {
    /// Extract zero or more recipes from any JSON-LD blob.
    ///
    /// Accepts:
    /// - a single object with `@type: "Recipe"`
    /// - an array of objects (some of which may be Recipes)
    /// - an `@graph` wrapper containing the above
    pub fn from_jsonld(json: &Value) -> Vec<ExtractedRecipe> {
        let mut out = Vec::new();
        Self::walk(json, &mut out);
        out
    }

    fn walk(v: &Value, out: &mut Vec<ExtractedRecipe>) {
        match v {
            Value::Array(arr) => {
                for x in arr {
                    Self::walk(x, out);
                }
            }
            Value::Object(map) => {
                if let Some(graph) = map.get("@graph") {
                    Self::walk(graph, out);
                }
                if Self::type_matches(map.get("@type"), "Recipe") {
                    if let Some(r) = Self::parse_recipe(map) {
                        out.push(r);
                    }
                }
            }
            _ => {}
        }
    }

    fn type_matches(t: Option<&Value>, want: &str) -> bool {
        match t {
            Some(Value::String(s)) => s == want,
            Some(Value::Array(arr)) => arr.iter().any(|x| x.as_str() == Some(want)),
            _ => false,
        }
    }

    fn parse_recipe(map: &serde_json::Map<String, Value>) -> Option<ExtractedRecipe> {
        let name = string_field(map.get("name"))?;

        let source_url = string_field(map.get("url"))
            .or_else(|| string_field(map.get("mainEntityOfPage")))
            .unwrap_or_default();
        let source_domain = Url::parse(&source_url)
            .ok()
            .and_then(|u| u.host_str().map(|s| s.to_string()))
            .unwrap_or_default();

        let ingredients = match map.get("recipeIngredient").or_else(|| map.get("ingredients")) {
            Some(Value::Array(arr)) => arr
                .iter()
                .filter_map(|v| v.as_str())
                .map(Self::parse_ingredient)
                .collect(),
            Some(Value::String(s)) => vec![Self::parse_ingredient(s)],
            _ => Vec::new(),
        };

        let instructions = map
            .get("recipeInstructions")
            .map(Self::parse_instructions)
            .unwrap_or_default();

        let nutrition = map.get("nutrition").and_then(parse_nutrition);

        let image_url = match map.get("image") {
            Some(Value::String(s)) => Some(s.clone()),
            Some(Value::Array(arr)) => arr.iter().find_map(|v| match v {
                Value::String(s) => Some(s.clone()),
                Value::Object(m) => m.get("url").and_then(|x| x.as_str()).map(String::from),
                _ => None,
            }),
            Some(Value::Object(m)) => m.get("url").and_then(|v| v.as_str()).map(String::from),
            _ => None,
        };

        let keywords = match map.get("keywords") {
            Some(Value::String(s)) => s.split(',').map(|x| x.trim().to_string()).collect(),
            Some(Value::Array(arr)) => arr.iter().filter_map(|v| v.as_str().map(String::from)).collect(),
            _ => Vec::new(),
        };

        let (rating_value, rating_count) = match map.get("aggregateRating") {
            Some(Value::Object(m)) => (
                m.get("ratingValue").and_then(parse_f64),
                m.get("ratingCount").or_else(|| m.get("reviewCount")).and_then(parse_i64),
            ),
            _ => (None, None),
        };

        Some(ExtractedRecipe {
            name,
            description: string_field(map.get("description")),
            ingredients,
            instructions,
            prep_time_minutes: map.get("prepTime").and_then(|v| v.as_str()).and_then(Self::parse_duration),
            cook_time_minutes: map.get("cookTime").and_then(|v| v.as_str()).and_then(Self::parse_duration),
            total_time_minutes: map.get("totalTime").and_then(|v| v.as_str()).and_then(Self::parse_duration),
            servings: map.get("recipeYield").and_then(parse_servings),
            nutrition,
            image_url,
            source_url,
            source_domain,
            cuisine: string_field(map.get("recipeCuisine")),
            category: string_field(map.get("recipeCategory")),
            keywords,
            rating_value,
            rating_count,
        })
    }

    /// Parse an ISO-8601 duration like `PT15M`, `PT1H`, `PT1H30M`, `PT2H` into minutes.
    pub fn parse_duration(iso: &str) -> Option<i32> {
        let s = iso.trim();
        if !s.starts_with("PT") {
            // Some sites publish bare integers ("15") or "15 min" — best effort.
            let digits: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
            return digits.parse().ok();
        }
        let body = &s[2..];
        let mut total: i32 = 0;
        let mut num = String::new();
        for ch in body.chars() {
            if ch.is_ascii_digit() {
                num.push(ch);
            } else {
                let n: i32 = num.parse().ok()?;
                num.clear();
                match ch {
                    'H' => total += n * 60,
                    'M' => total += n,
                    'S' => { /* drop sub-minute */ }
                    _ => return None,
                }
            }
        }
        if !num.is_empty() {
            // trailing number with no unit — assume minutes
            total += num.parse::<i32>().ok()?;
        }
        Some(total)
    }

    /// Parse "2 cups all-purpose flour" into structured form.
    pub fn parse_ingredient(line: &str) -> RawIngredient {
        let raw_text = line.trim().to_string();
        let mut tokens: Vec<&str> = raw_text.split_whitespace().collect();
        if tokens.is_empty() {
            return RawIngredient { raw_text, ..Default::default() };
        }

        // Quantity may be "2", "1.5", "1/2", or "1 1/2".
        let mut quantity: Option<f64> = None;
        if let Some(q) = parse_qty_token(tokens[0]) {
            quantity = Some(q);
            tokens.remove(0);
            // mixed fraction "1 1/2"
            if let Some(rest) = tokens.first().and_then(|t| parse_fraction(t)) {
                quantity = Some(quantity.unwrap() + rest);
                tokens.remove(0);
            }
        }

        let unit = tokens.first().and_then(|t| {
            let lower = t.to_lowercase();
            if is_unit(&lower) { Some(lower) } else { None }
        });
        if unit.is_some() {
            tokens.remove(0);
        }

        let item = tokens.join(" ").trim_start_matches("of ").to_string();

        RawIngredient {
            raw_text,
            quantity,
            unit,
            item,
        }
    }

    /// Normalize HowToStep / HowToSection / string / array structures into flat steps.
    pub fn parse_instructions(value: &Value) -> Vec<String> {
        let mut out = Vec::new();
        Self::walk_instructions(value, &mut out);
        out
    }

    fn walk_instructions(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::String(s) => {
                for line in s.split('\n') {
                    let t = line.trim();
                    if !t.is_empty() {
                        out.push(t.to_string());
                    }
                }
            }
            Value::Array(arr) => {
                for x in arr {
                    Self::walk_instructions(x, out);
                }
            }
            Value::Object(m) => {
                let ty = m.get("@type").and_then(|x| x.as_str()).unwrap_or("");
                if ty == "HowToSection" {
                    if let Some(items) = m.get("itemListElement") {
                        Self::walk_instructions(items, out);
                    }
                } else if let Some(text) = m.get("text").and_then(|v| v.as_str()) {
                    let t = text.trim();
                    if !t.is_empty() {
                        out.push(t.to_string());
                    }
                } else if let Some(name) = m.get("name").and_then(|v| v.as_str()) {
                    let t = name.trim();
                    if !t.is_empty() {
                        out.push(t.to_string());
                    }
                }
            }
            _ => {}
        }
    }
}

// ---------- helpers ----------

fn string_field(v: Option<&Value>) -> Option<String> {
    match v? {
        Value::String(s) => Some(s.trim().to_string()),
        Value::Object(m) => m.get("@id").or_else(|| m.get("url")).and_then(|x| x.as_str()).map(String::from),
        _ => None,
    }
}

fn parse_f64(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

fn parse_i64(v: &Value) -> Option<i64> {
    match v {
        Value::Number(n) => n.as_i64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

fn parse_servings(v: &Value) -> Option<i32> {
    match v {
        Value::Number(n) => n.as_i64().map(|x| x as i32),
        Value::String(s) => {
            let digits: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
            digits.parse().ok()
        }
        Value::Array(arr) => arr.first().and_then(parse_servings),
        _ => None,
    }
}

fn parse_nutrition(v: &Value) -> Option<NutritionInfo> {
    let m = v.as_object()?;
    let g = |k: &str| -> Option<f64> {
        m.get(k).and_then(|v| match v {
            Value::Number(n) => n.as_f64(),
            Value::String(s) => {
                let digits: String = s.chars()
                    .take_while(|c| c.is_ascii_digit() || *c == '.')
                    .collect();
                digits.parse().ok()
            }
            _ => None,
        })
    };
    Some(NutritionInfo {
        calories: g("calories"),
        protein_g: g("proteinContent"),
        carbs_g: g("carbohydrateContent"),
        fat_g: g("fatContent"),
        fiber_g: g("fiberContent"),
        sugar_g: g("sugarContent"),
        sodium_mg: g("sodiumContent"),
    })
}

fn parse_qty_token(t: &str) -> Option<f64> {
    if let Ok(n) = t.parse::<f64>() {
        return Some(n);
    }
    parse_fraction(t)
}

fn parse_fraction(t: &str) -> Option<f64> {
    let (a, b) = t.split_once('/')?;
    let a: f64 = a.parse().ok()?;
    let b: f64 = b.parse().ok()?;
    if b == 0.0 { None } else { Some(a / b) }
}

fn is_unit(s: &str) -> bool {
    matches!(
        s,
        "cup" | "cups"
            | "tsp" | "teaspoon" | "teaspoons"
            | "tbsp" | "tablespoon" | "tablespoons"
            | "oz" | "ounce" | "ounces"
            | "lb" | "lbs" | "pound" | "pounds"
            | "g" | "gram" | "grams"
            | "kg" | "kilogram" | "kilograms"
            | "ml" | "milliliter" | "milliliters"
            | "l" | "liter" | "liters"
            | "pinch" | "dash" | "clove" | "cloves"
            | "can" | "cans" | "package" | "packages" | "pkg"
            | "slice" | "slices" | "stick" | "sticks"
            | "quart" | "quarts" | "pint" | "pints" | "gallon" | "gallons"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn duration_pt15m() {
        assert_eq!(RecipeExtractor::parse_duration("PT15M"), Some(15));
    }

    #[test]
    fn duration_pt1h() {
        assert_eq!(RecipeExtractor::parse_duration("PT1H"), Some(60));
    }

    #[test]
    fn duration_pt1h30m() {
        assert_eq!(RecipeExtractor::parse_duration("PT1H30M"), Some(90));
    }

    #[test]
    fn duration_pt2h() {
        assert_eq!(RecipeExtractor::parse_duration("PT2H"), Some(120));
    }

    #[test]
    fn duration_with_seconds() {
        assert_eq!(RecipeExtractor::parse_duration("PT1H30M45S"), Some(90));
    }

    #[test]
    fn duration_bare_int() {
        assert_eq!(RecipeExtractor::parse_duration("15"), Some(15));
    }

    #[test]
    fn ingredient_simple() {
        let r = RecipeExtractor::parse_ingredient("2 cups all-purpose flour");
        assert_eq!(r.quantity, Some(2.0));
        assert_eq!(r.unit.as_deref(), Some("cups"));
        assert_eq!(r.item, "all-purpose flour");
    }

    #[test]
    fn ingredient_fraction() {
        let r = RecipeExtractor::parse_ingredient("1/2 tsp salt");
        assert_eq!(r.quantity, Some(0.5));
        assert_eq!(r.unit.as_deref(), Some("tsp"));
        assert_eq!(r.item, "salt");
    }

    #[test]
    fn ingredient_mixed_fraction() {
        let r = RecipeExtractor::parse_ingredient("1 1/2 cups sugar");
        assert_eq!(r.quantity, Some(1.5));
        assert_eq!(r.unit.as_deref(), Some("cups"));
        assert_eq!(r.item, "sugar");
    }

    #[test]
    fn ingredient_no_unit() {
        let r = RecipeExtractor::parse_ingredient("3 eggs");
        assert_eq!(r.quantity, Some(3.0));
        assert_eq!(r.unit, None);
        assert_eq!(r.item, "eggs");
    }

    #[test]
    fn extract_simple_recipe() {
        let j = json!({
            "@context": "https://schema.org",
            "@type": "Recipe",
            "name": "Pancakes",
            "url": "https://example.com/pancakes",
            "recipeIngredient": ["2 cups flour", "1 tsp salt"],
            "recipeInstructions": [
                {"@type": "HowToStep", "text": "Mix dry."},
                {"@type": "HowToStep", "text": "Add wet."}
            ],
            "prepTime": "PT10M",
            "cookTime": "PT15M",
            "totalTime": "PT25M",
            "recipeYield": "4",
            "nutrition": {"@type": "NutritionInformation", "calories": "320 kcal"}
        });
        let recipes = RecipeExtractor::from_jsonld(&j);
        assert_eq!(recipes.len(), 1);
        let r = &recipes[0];
        assert_eq!(r.name, "Pancakes");
        assert_eq!(r.ingredients.len(), 2);
        assert_eq!(r.instructions.len(), 2);
        assert_eq!(r.prep_time_minutes, Some(10));
        assert_eq!(r.cook_time_minutes, Some(15));
        assert_eq!(r.total_time_minutes, Some(25));
        assert_eq!(r.servings, Some(4));
        assert_eq!(r.source_domain, "example.com");
        assert_eq!(r.nutrition.as_ref().unwrap().calories, Some(320.0));
    }

    #[test]
    fn extract_from_graph() {
        let j = json!({
            "@context": "https://schema.org",
            "@graph": [
                {"@type": "WebPage", "name": "page"},
                {"@type": "Recipe", "name": "Soup", "url": "https://x.test/s"}
            ]
        });
        let recipes = RecipeExtractor::from_jsonld(&j);
        assert_eq!(recipes.len(), 1);
        assert_eq!(recipes[0].name, "Soup");
    }

    #[test]
    fn instructions_string_form() {
        let v = json!("Step one.\nStep two.");
        let steps = RecipeExtractor::parse_instructions(&v);
        assert_eq!(steps, vec!["Step one.", "Step two."]);
    }

    #[test]
    fn instructions_howto_section() {
        let v = json!([{
            "@type": "HowToSection",
            "name": "Dough",
            "itemListElement": [
                {"@type": "HowToStep", "text": "Knead it."}
            ]
        }]);
        let steps = RecipeExtractor::parse_instructions(&v);
        assert_eq!(steps, vec!["Knead it."]);
    }
}
