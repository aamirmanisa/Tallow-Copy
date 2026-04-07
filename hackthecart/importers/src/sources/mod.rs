//! Source trust scores for conflict resolution during merging.

pub const SOURCE_PRIORITY: &[(&str, f64)] = &[
    ("usda_fdc", 1.0),         // Public domain, authoritative
    ("open_food_facts", 0.85), // Community, ODbL
    ("wikidata", 0.80),        // Community, CC0
    ("retailer_api", 0.95),    // First-party
    ("scraped", 0.70),         // Third-party scrape
    ("user_reported", 0.75),   // User submissions
];

pub fn trust(source: &str) -> f64 {
    SOURCE_PRIORITY
        .iter()
        .find(|(k, _)| *k == source)
        .map(|(_, v)| *v)
        .unwrap_or(0.5)
}
