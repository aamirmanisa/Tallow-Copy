//! Natural language query parser for grocery search.
//!
//! Extracts intent (price, dietary, SNAP, sale) from free-form queries and
//! produces a cleaned search string + filters + sort overrides. This lets
//! users type things like "cheap eggs", "gluten free bread under $5", or
//! "organic milk on sale" and get smart results.

use regex::Regex;
use std::sync::LazyLock;

/// Parsed output from analysing a raw user query.
#[derive(Debug, Clone)]
pub struct ParsedQuery {
    /// Cleaned search text to send to Meilisearch.
    pub search_text: String,
    /// Sort override (e.g. "price_asc"), if intent detected.
    pub sort_override: Option<String>,
    /// Extra Meilisearch filter clauses to AND into the request.
    pub extra_filters: Vec<String>,
    /// Recommended semanticRatio for hybrid search (0.0–1.0).
    pub semantic_ratio: f32,
    /// Detected query intent for logging/analytics.
    pub intent: QueryIntent,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum QueryIntent {
    /// Exact product name or UPC ("Cheerios 18oz", "0041800132058")
    ExactProduct,
    /// Category-level browse ("snacks", "dairy")
    CategoryBrowse,
    /// Attribute-qualified search ("gluten free bread", "organic milk")
    AttributeSearch,
    /// Price-constrained ("eggs under $3", "cheap bread")
    PriceConstrained,
    /// Vague / conversational ("something for dinner", "party food")
    VagueIntent,
    /// Comparison intent ("cheapest milk", "best deal on chicken")
    Comparison,
    /// Default — no clear intent
    General,
}

// ─── Regex patterns (compiled once) ───

static RE_PRICE_UNDER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:under|less\s+than|below|max)\s*\$?\s*(\d+(?:\.\d{1,2})?)").unwrap()
});
static RE_PRICE_OVER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:over|more\s+than|above|min)\s*\$?\s*(\d+(?:\.\d{1,2})?)").unwrap()
});
static RE_PRICE_BETWEEN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:between|from)\s*\$?\s*(\d+(?:\.\d{1,2})?)\s*(?:to|and|-)\s*\$?\s*(\d+(?:\.\d{1,2})?)").unwrap()
});
static RE_CHEAP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(cheap(?:est)?|budget|affordable|low[\s-]?price|bargain|value|inexpensive|economical)\b").unwrap()
});
static RE_EXPENSIVE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(expensive|premium|luxury|high[\s-]?end|fancy|gourmet|top[\s-]?shelf)\b")
        .unwrap()
});
static RE_BEST_DEAL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(best\s+deal|best\s+price|best\s+value|biggest\s+savings?)\b").unwrap()
});
static RE_ON_SALE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(on\s+sale|deals?|discount(?:ed)?|clearance|savings?|marked\s+down|reduced|special\s+offer)\b").unwrap()
});
static RE_SNAP: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b(snap|ebt|food\s*stamps?|lone\s*star)\b").unwrap());

// Dietary patterns → (regex, filter value)
static DIETARY_PATTERNS: LazyLock<Vec<(Regex, &'static str)>> = LazyLock::new(|| {
    vec![
        (
            Regex::new(r"(?i)\bgluten[\s-]?free\b").unwrap(),
            "gluten_free",
        ),
        (Regex::new(r"(?i)\borganic\b").unwrap(), "organic"),
        (Regex::new(r"(?i)\bvegan\b").unwrap(), "vegan"),
        (Regex::new(r"(?i)\bvegetarian\b").unwrap(), "vegetarian"),
        (Regex::new(r"(?i)\bketo\b").unwrap(), "keto"),
        (
            Regex::new(r"(?i)\bdairy[\s-]?free\b").unwrap(),
            "dairy_free",
        ),
        (Regex::new(r"(?i)\bnut[\s-]?free\b").unwrap(), "nut_free"),
        (
            Regex::new(r"(?i)\bsugar[\s-]?free\b").unwrap(),
            "sugar_free",
        ),
        (
            Regex::new(r"(?i)\blow[\s-]?sodium\b").unwrap(),
            "low_sodium",
        ),
        (Regex::new(r"(?i)\blow[\s-]?salt\b").unwrap(), "low_sodium"),
        (Regex::new(r"(?i)\blow[\s-]?carb\b").unwrap(), "low_carb"),
        (
            Regex::new(r"(?i)\bhigh[\s-]?protein\b").unwrap(),
            "high_protein",
        ),
        (
            Regex::new(r"(?i)\bwhole[\s-]?grain\b").unwrap(),
            "whole_grain",
        ),
        (Regex::new(r"(?i)\bnon[\s-]?gmo\b").unwrap(), "non_gmo"),
        (Regex::new(r"(?i)\bkosher\b").unwrap(), "kosher"),
        (Regex::new(r"(?i)\bhalal\b").unwrap(), "halal"),
        (Regex::new(r"(?i)\bpaleo\b").unwrap(), "paleo"),
        (
            Regex::new(r"(?i)\bplant[\s-]?based\b").unwrap(),
            "plant_based",
        ),
        (Regex::new(r"(?i)\bnatural\b").unwrap(), "natural"),
        (Regex::new(r"(?i)\bfresh\b").unwrap(), "fresh"),
    ]
});

// Vague / conversational queries that need high semantic ratio
static VAGUE_PATTERNS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    vec![
        Regex::new(r"(?i)\bsomething\s+(for|to)\b").unwrap(),
        Regex::new(r"(?i)\bwhat\s+(goes|pairs|to)\b").unwrap(),
        Regex::new(r"(?i)\bideas?\s+for\b").unwrap(),
        Regex::new(r"(?i)\b(dinner|lunch|breakfast|brunch|snack)\s*(ideas?|options?|recipes?)?\b")
            .unwrap(),
        Regex::new(r"(?i)\bparty\s*(food|snacks?|drinks?)?\b").unwrap(),
        Regex::new(r"(?i)\bkids?\s*(lunch|snack|food|meal)\b").unwrap(),
        Regex::new(r"(?i)\bquick\s*(meal|dinner|lunch|breakfast)\b").unwrap(),
        Regex::new(r"(?i)\bhealthy\s*(snack|meal|food|option|choice)s?\b").unwrap(),
        Regex::new(r"(?i)\bmeal\s*prep\b").unwrap(),
        Regex::new(r"(?i)\bgame\s*day\b").unwrap(),
        Regex::new(r"(?i)\bcookout\b").unwrap(),
        Regex::new(r"(?i)\btailgat(e|ing)\b").unwrap(),
        Regex::new(r"(?i)\bbbq\b").unwrap(),
    ]
});

// Category keywords → known department/category names
static CATEGORY_KEYWORDS: LazyLock<Vec<(&'static str, &'static str)>> = LazyLock::new(|| {
    vec![
        ("dairy", "Dairy & Eggs"),
        ("meat", "Meat & Seafood"),
        ("seafood", "Meat & Seafood"),
        ("produce", "Produce"),
        ("fruits", "Produce"),
        ("vegetables", "Produce"),
        ("bakery", "Bakery"),
        ("deli", "Deli"),
        ("frozen", "Frozen"),
        ("pantry", "Pantry"),
        ("snacks", "Snacks"),
        ("beverages", "Beverages"),
        ("drinks", "Beverages"),
        ("household", "Household"),
        ("baby", "Baby & Pet"),
        ("pet", "Baby & Pet"),
        ("condiments", "Condiments & Sauces"),
        ("breakfast", "Breakfast"),
        ("international", "International"),
    ]
});

/// Parse a raw user query into structured search parameters.
pub fn parse_query(raw: &str) -> ParsedQuery {
    let mut text = raw.trim().to_string();
    let mut sort_override: Option<String> = None;
    let mut extra_filters: Vec<String> = Vec::new();
    let mut intent = QueryIntent::General;
    let mut has_price_intent = false;
    let mut has_dietary_intent = false;
    let mut has_sale_intent = false;

    // ── 1. Price constraints ──

    // "under $5" / "less than 3.50"
    if let Some(caps) = RE_PRICE_UNDER.captures(&text) {
        let price_str = caps.get(1).unwrap().as_str();
        if let Ok(price) = price_str.parse::<f64>() {
            let cents = (price * 100.0).round() as i64;
            extra_filters.push(format!("min_price_cents <= {}", cents));
            has_price_intent = true;
        }
        text = RE_PRICE_UNDER.replace(&text, "").to_string();
    }

    // "over $10"
    if let Some(caps) = RE_PRICE_OVER.captures(&text) {
        let price_str = caps.get(1).unwrap().as_str();
        if let Ok(price) = price_str.parse::<f64>() {
            let cents = (price * 100.0).round() as i64;
            extra_filters.push(format!("min_price_cents >= {}", cents));
            has_price_intent = true;
        }
        text = RE_PRICE_OVER.replace(&text, "").to_string();
    }

    // "between $3 and $8"
    if let Some(caps) = RE_PRICE_BETWEEN.captures(&text) {
        let lo = caps.get(1).unwrap().as_str().parse::<f64>().unwrap_or(0.0);
        let hi = caps
            .get(2)
            .unwrap()
            .as_str()
            .parse::<f64>()
            .unwrap_or(999.0);
        extra_filters.push(format!(
            "min_price_cents >= {}",
            (lo * 100.0).round() as i64
        ));
        extra_filters.push(format!(
            "min_price_cents <= {}",
            (hi * 100.0).round() as i64
        ));
        has_price_intent = true;
        text = RE_PRICE_BETWEEN.replace(&text, "").to_string();
    }

    // ── 2. Sort intent ──

    // "cheapest X" / "cheap X"
    if RE_CHEAP.is_match(&text) {
        sort_override = Some("price_asc".into());
        has_price_intent = true;
        intent = QueryIntent::PriceConstrained;
        text = RE_CHEAP.replace_all(&text, "").to_string();
    }

    // "expensive X" / "premium X"
    if RE_EXPENSIVE.is_match(&text) {
        sort_override = Some("price_desc".into());
        intent = QueryIntent::Comparison;
        text = RE_EXPENSIVE.replace_all(&text, "").to_string();
    }

    // "best deal on X"
    if RE_BEST_DEAL.is_match(&text) {
        sort_override = Some("price_asc".into());
        has_price_intent = true;
        intent = QueryIntent::Comparison;
        text = RE_BEST_DEAL.replace_all(&text, "").to_string();
    }

    // ── 3. Sale intent ──

    if RE_ON_SALE.is_match(&text) {
        extra_filters.push("on_sale = true".into());
        has_sale_intent = true;
        text = RE_ON_SALE.replace_all(&text, "").to_string();
    }

    // ── 4. SNAP/EBT ──

    if RE_SNAP.is_match(&text) {
        extra_filters.push("snap_eligible = true".into());
        text = RE_SNAP.replace_all(&text, "").to_string();
    }

    // ── 5. Dietary filters ──

    for (re, tag) in DIETARY_PATTERNS.iter() {
        if re.is_match(&text) {
            extra_filters.push(format!("dietary_tags = \"{}\"", tag));
            has_dietary_intent = true;
            text = re.replace_all(&text, "").to_string();
        }
    }

    // ── 6. Clean up the remaining text ──

    // Collapse multiple spaces
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let text = text.trim().to_string();

    // ── 7. Classify intent ──

    if intent == QueryIntent::General {
        // Check for vague / conversational queries
        let is_vague = VAGUE_PATTERNS.iter().any(|re| re.is_match(raw));
        if is_vague {
            intent = QueryIntent::VagueIntent;
        } else if has_price_intent {
            intent = QueryIntent::PriceConstrained;
        } else if has_dietary_intent || has_sale_intent {
            intent = QueryIntent::AttributeSearch;
        } else if text.len() <= 2 || is_likely_category(&text) {
            intent = QueryIntent::CategoryBrowse;
        } else if looks_like_exact_product(&text) {
            intent = QueryIntent::ExactProduct;
        }
    }

    // ── 8. Set semantic ratio based on intent ──

    let semantic_ratio = match intent {
        QueryIntent::ExactProduct => 0.1,
        QueryIntent::CategoryBrowse => 0.3,
        QueryIntent::AttributeSearch => 0.4,
        QueryIntent::PriceConstrained => 0.2,
        QueryIntent::Comparison => 0.2,
        QueryIntent::VagueIntent => 0.75,
        QueryIntent::General => 0.35,
    };

    // If the cleaned text is empty (user typed only intent words like "cheap"),
    // fall back to the original query
    let search_text = if text.is_empty() {
        raw.trim().to_string()
    } else {
        text
    };

    ParsedQuery {
        search_text,
        sort_override,
        extra_filters,
        semantic_ratio,
        intent,
    }
}

fn is_likely_category(text: &str) -> bool {
    let lower = text.to_lowercase();
    CATEGORY_KEYWORDS.iter().any(|(kw, _)| lower == *kw)
}

fn looks_like_exact_product(text: &str) -> bool {
    // UPC barcode
    if text.chars().all(|c| c.is_ascii_digit()) && text.len() >= 8 {
        return true;
    }
    // Capitalised brand + specific size ("Cheerios 18oz", "Tide 64 fl oz")
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.len() >= 2 {
        let has_number = words.iter().any(|w| w.chars().any(|c| c.is_ascii_digit()));
        let first_capital = words[0].chars().next().map_or(false, |c| c.is_uppercase());
        if has_number && first_capital {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cheap_eggs() {
        let p = parse_query("cheap eggs");
        assert_eq!(p.search_text, "eggs");
        assert_eq!(p.sort_override.as_deref(), Some("price_asc"));
        assert!(p.extra_filters.is_empty());
    }

    #[test]
    fn gluten_free_bread_under_5() {
        let p = parse_query("gluten free bread under $5");
        assert_eq!(p.search_text, "bread");
        assert!(p.extra_filters.iter().any(|f| f.contains("dietary_tags")));
        assert!(p.extra_filters.iter().any(|f| f.contains("500")));
    }

    #[test]
    fn organic_milk_on_sale() {
        let p = parse_query("organic milk on sale");
        assert_eq!(p.search_text, "milk");
        assert!(p.extra_filters.iter().any(|f| f.contains("organic")));
        assert!(p.extra_filters.iter().any(|f| f.contains("on_sale")));
    }

    #[test]
    fn snap_eligible_chicken() {
        let p = parse_query("ebt chicken");
        assert_eq!(p.search_text, "chicken");
        assert!(p.extra_filters.iter().any(|f| f.contains("snap_eligible")));
    }

    #[test]
    fn vague_dinner_query() {
        let p = parse_query("something for dinner");
        assert_eq!(p.intent, QueryIntent::VagueIntent);
        assert!(p.semantic_ratio > 0.5);
    }

    #[test]
    fn exact_product_upc() {
        let p = parse_query("0041800132058");
        assert_eq!(p.intent, QueryIntent::ExactProduct);
        assert!(p.semantic_ratio < 0.2);
    }

    #[test]
    fn best_deal_on_milk() {
        let p = parse_query("best deal on milk");
        assert_eq!(p.search_text, "on milk");
        assert_eq!(p.sort_override.as_deref(), Some("price_asc"));
    }

    #[test]
    fn halal_chicken_under_10() {
        let p = parse_query("halal chicken under $10");
        assert_eq!(p.search_text, "chicken");
        assert!(p.extra_filters.iter().any(|f| f.contains("halal")));
        assert!(p.extra_filters.iter().any(|f| f.contains("1000")));
    }
}
