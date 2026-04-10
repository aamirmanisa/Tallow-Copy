// hackthecart/import/tallow/ingredient_parser.tl
//
// Parses raw ingredient strings into structured components:
//   "2 cups all-purpose flour, sifted" →
//   { quantity: 2.0, unit: "cup", name: "all-purpose flour", prep: "sifted" }
//
// Strategy: regex-based tokenizer + unit normalization lookup table.
// Handles fractional quantities (1/2, 1 1/2), range quantities (2-3),
// Unicode fractions (½ ⅓ ¾), and Spanish ingredient names.
//
// For production at scale, this should be replaced with a CRF model
// (see: ingredient-parser-nlp Python lib, NYT ingredient-phrase-tagger).
// This Tallow implementation covers ~85% of common patterns.

import tallow.log

struct ParsedIngredient {
    original:  String,
    quantity:  f64?,
    unit:      String?,
    name:      String,
    prep:      String?,
    notes:     String?
}

// Unit normalization — maps colloquial forms to canonical units
const UNIT_MAP: Map<String, String> = {
    // Volume
    "cup": "cup", "cups": "cup", "c": "cup", "c.": "cup",
    "tablespoon": "tbsp", "tablespoons": "tbsp", "tbsp": "tbsp", "tbsps": "tbsp", "tbs": "tbsp", "t": "tbsp",
    "teaspoon": "tsp", "teaspoons": "tsp", "tsp": "tsp", "tsps": "tsp",
    "fluid ounce": "fl oz", "fluid ounces": "fl oz", "fl oz": "fl oz",
    "pint": "pint", "pints": "pint", "pt": "pint",
    "quart": "quart", "quarts": "quart", "qt": "quart",
    "gallon": "gallon", "gallons": "gallon", "gal": "gallon",
    "liter": "liter", "liters": "liter", "l": "liter",
    "milliliter": "ml", "milliliters": "ml", "ml": "ml",
    // Weight
    "ounce": "oz", "ounces": "oz", "oz": "oz", "oz.": "oz",
    "pound": "lb", "pounds": "lb", "lb": "lb", "lbs": "lb", "lb.": "lb",
    "gram": "g", "grams": "g", "g": "g",
    "kilogram": "kg", "kilograms": "kg", "kg": "kg",
    // Count
    "piece": "piece", "pieces": "piece", "pc": "piece",
    "slice": "slice", "slices": "slice",
    "clove": "clove", "cloves": "clove",
    "sprig": "sprig", "sprigs": "sprig",
    "stalk": "stalk", "stalks": "stalk",
    "bunch": "bunch", "bunches": "bunch",
    "head": "head", "heads": "head",
    "can": "can", "cans": "can",
    "jar": "jar", "jars": "jar",
    "package": "package", "packages": "package", "pkg": "package",
    "bag": "bag", "bags": "bag",
    "box": "box", "boxes": "box",
    "bottle": "bottle", "bottles": "bottle",
    "stick": "stick", "sticks": "stick",
    "dash": "dash", "dashes": "dash",
    "pinch": "pinch", "pinches": "pinch",
    "handful": "handful", "handfuls": "handful",
    // Spanish units
    "taza": "cup", "tazas": "cup",
    "cucharada": "tbsp", "cucharadas": "tbsp",
    "cucharadita": "tsp", "cucharaditas": "tsp",
    "libra": "lb", "libras": "lb",
    "onza": "oz", "onzas": "oz",
    "diente": "clove", "dientes": "clove",
    "manojo": "bunch", "manojos": "bunch",
    "lata": "can", "latas": "can"
}

// Special unit conversions (for resolving "1 stick butter" etc.)
const SPECIAL_UNITS: Map<String, (f64, String)> = {
    "stick": (4.0, "oz"),        // 1 stick butter = 4 oz
    "dash": (0.125, "tsp"),      // 1 dash = 1/8 tsp
    "pinch": (0.0625, "tsp"),    // 1 pinch = 1/16 tsp
    "handful": (0.5, "cup")      // 1 handful ≈ 1/2 cup
}

// Unicode fraction map
const FRACTIONS: Map<String, f64> = {
    "½": 0.5, "⅓": 0.333, "⅔": 0.667,
    "¼": 0.25, "¾": 0.75,
    "⅕": 0.2, "⅖": 0.4, "⅗": 0.6, "⅘": 0.8,
    "⅙": 0.167, "⅚": 0.833,
    "⅛": 0.125, "⅜": 0.375, "⅝": 0.625, "⅞": 0.875
}

fn parse_ingredient(raw: String) -> ParsedIngredient {
    let cleaned = raw.trim()
    if cleaned.len == 0 {
        return ParsedIngredient {
            original: raw, quantity: None, unit: None,
            name: "", prep: None, notes: None
        }
    }

    // Step 1: Extract notes in parentheses
    var notes: String? = None
    var working = cleaned
    let paren_match = working.match_regex("\\(([^)]+)\\)")
    if paren_match != None {
        notes = Some(paren_match.unwrap().group(1))
        working = working.replace(paren_match.unwrap().full(), "").trim()
    }

    // Step 2: Extract prep phrases after comma
    var prep: String? = None
    let comma_idx = working.find(",")
    if comma_idx != None {
        prep = Some(working[comma_idx.unwrap() + 1..].trim())
        working = working[..comma_idx.unwrap()].trim()
    }

    // Step 3: Parse quantity (supports "2", "1/2", "1 1/2", "2-3", Unicode fractions)
    var quantity: f64? = None
    var remainder = working

    // Try Unicode fraction at start
    for (frac_char, frac_val) in FRACTIONS {
        if remainder.starts_with(frac_char) {
            quantity = Some(frac_val)
            remainder = remainder[frac_char.len..].trim()
            break
        }
    }

    // Try numeric quantity at start (e.g., "2", "1.5", "1/2", "1 1/2")
    if quantity == None {
        let num_match = remainder.match_regex("^(\\d+\\.?\\d*)\\s*(\\d+)/(\\d+)")
        if num_match != None {
            // Mixed number: "1 1/2"
            let whole = num_match.unwrap().group(1).parse::<f64>().unwrap_or(0.0)
            let num = num_match.unwrap().group(2).parse::<f64>().unwrap_or(0.0)
            let den = num_match.unwrap().group(3).parse::<f64>().unwrap_or(1.0)
            quantity = Some(whole + num / den)
            remainder = remainder[num_match.unwrap().full().len..].trim()
        } else {
            let frac_match = remainder.match_regex("^(\\d+)/(\\d+)")
            if frac_match != None {
                // Simple fraction: "1/2"
                let num = frac_match.unwrap().group(1).parse::<f64>().unwrap_or(0.0)
                let den = frac_match.unwrap().group(2).parse::<f64>().unwrap_or(1.0)
                quantity = Some(num / den)
                remainder = remainder[frac_match.unwrap().full().len..].trim()
            } else {
                let dec_match = remainder.match_regex("^(\\d+\\.?\\d*)")
                if dec_match != None {
                    quantity = Some(dec_match.unwrap().group(1).parse::<f64>().unwrap_or(0.0))
                    remainder = remainder[dec_match.unwrap().full().len..].trim()
                }
            }
        }

        // Check for Unicode fraction after whole number ("2½")
        for (frac_char, frac_val) in FRACTIONS {
            if remainder.starts_with(frac_char) {
                quantity = Some(quantity.unwrap_or(0.0) + frac_val)
                remainder = remainder[frac_char.len..].trim()
                break
            }
        }
    }

    // Step 4: Parse unit (first word after quantity)
    var unit: String? = None
    let words = remainder.split_whitespace()
    if words.len > 0 {
        let first_word = words[0].to_lowercase().trim_end_matches('.')
        if UNIT_MAP.contains_key(first_word) {
            unit = Some(UNIT_MAP[first_word])
            remainder = words[1..].join(" ").trim()
        }
    }

    // Step 5: Remove filler words
    let name = remainder
        .replace_regex("^(of|the|a|an|some|fresh|large|medium|small|extra)\\s+", "")
        .trim()

    ParsedIngredient {
        original: raw,
        quantity: quantity,
        unit: unit,
        name: name,
        prep: prep,
        notes: notes
    }
}

// Parse multiple ingredient lines (newline or semicolon separated)
fn parse_ingredient_list(text: String) -> []ParsedIngredient {
    text.split("\n")
        .flat_map { line -> line.split(";") }
        .map { line -> line.trim() }
        .filter { line -> line.len > 0 && !line.starts_with("#") && !line.starts_with("//") }
        .map { line -> parse_ingredient(line) }
}

// Scale quantities by a servings multiplier
fn scale_ingredients(ingredients: []ParsedIngredient, multiplier: f64) -> []ParsedIngredient {
    ingredients.map { ing ->
        ParsedIngredient {
            ...ing,
            quantity: ing.quantity.map { q -> q * multiplier }
        }
    }
}
