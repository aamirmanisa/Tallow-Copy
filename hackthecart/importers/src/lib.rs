//! Shared utilities for HackTheCart data importers.
//!
//! Provides canonical ID generation, brand normalization, size parsing,
//! a thin database connection wrapper, and source-priority-aware merging.

pub mod sources;
pub mod recipe;

use anyhow::Result;
use sha2::{Digest, Sha256};

/// Generate a deterministic canonical product ID from brand/name/size/unit.
///
/// The same product across multiple sources should hash to the same id so
/// that we can merge records cleanly.
pub fn canonical_id(brand: &str, name: &str, size: f64, unit: &str) -> String {
    let nb = normalize_brand(brand);
    let nn = name.trim().to_lowercase();
    let nu = unit.trim().to_lowercase();
    let key = format!("{nb}|{nn}|{size:.4}|{nu}");
    let mut hasher = Sha256::new();
    hasher.update(key.as_bytes());
    format!("{:x}", hasher.finalize())
}

/// Normalize a raw brand string to a canonical form.
///
/// - lowercases
/// - strips common corporate suffixes (inc, llc, co, ltd, corp)
/// - collapses whitespace and punctuation
pub fn normalize_brand(raw: &str) -> String {
    let lowered = raw.to_lowercase();
    let cleaned: String = lowered
        .chars()
        .map(|c| if c.is_alphanumeric() || c.is_whitespace() { c } else { ' ' })
        .collect();

    let suffixes = [
        " incorporated", " inc", " llc", " l l c", " ltd", " limited",
        " co", " corp", " corporation", " company", " gmbh", " sa",
    ];
    let mut s = cleaned.trim().to_string();
    let mut changed = true;
    while changed {
        changed = false;
        for suf in &suffixes {
            if s.ends_with(suf) {
                s.truncate(s.len() - suf.len());
                s = s.trim().to_string();
                changed = true;
            }
        }
    }

    // collapse internal whitespace
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Parse a size string like "12 fl oz", "1.5L", "750 ml" into (value, unit).
pub fn parse_size(text: &str) -> Option<(f64, String)> {
    let t = text.trim().to_lowercase();
    if t.is_empty() {
        return None;
    }

    // walk: collect leading number (digits, dot, comma), then unit
    let mut num = String::new();
    let mut idx = 0;
    for (i, ch) in t.char_indices() {
        if ch.is_ascii_digit() || ch == '.' || ch == ',' {
            num.push(if ch == ',' { '.' } else { ch });
            idx = i + ch.len_utf8();
        } else if ch.is_whitespace() && num.is_empty() {
            idx = i + ch.len_utf8();
            continue;
        } else {
            break;
        }
    }

    if num.is_empty() {
        return None;
    }
    let value: f64 = num.parse().ok()?;
    let unit = t[idx..].trim().to_string();
    let unit = if unit.is_empty() { "unit".to_string() } else { unit };
    Some((value, unit))
}

/// Thin async wrapper around a sqlx Postgres pool.
pub struct Database {
    pub pool: sqlx::PgPool,
}

impl Database {
    pub async fn connect(url: &str) -> Result<Self> {
        let pool = sqlx::postgres::PgPoolOptions::new()
            .max_connections(8)
            .connect(url)
            .await?;
        Ok(Self { pool })
    }
}

/// Minimal canonical product representation used by importers.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct CanonicalProduct {
    pub id: String,
    pub upc: Option<String>,
    pub brand: String,
    pub name: String,
    pub size_value: Option<f64>,
    pub size_unit: Option<String>,
    pub category: Option<String>,
    pub image_url: Option<String>,
    pub source: String,
    pub trust_score: f64,
    pub extra: serde_json::Value,
}

/// Merge an incoming product into an existing one based on source priority.
///
/// Higher trust source wins on conflicting scalar fields. Missing fields on
/// either side are filled in opportunistically. Extra JSON metadata is merged
/// shallowly.
pub fn merge_product(
    existing: &CanonicalProduct,
    incoming: &CanonicalProduct,
    source_priority: &[(&str, f64)],
) -> CanonicalProduct {
    let trust = |s: &str| -> f64 {
        source_priority
            .iter()
            .find(|(k, _)| *k == s)
            .map(|(_, v)| *v)
            .unwrap_or(0.5)
    };
    let et = trust(&existing.source);
    let it = trust(&incoming.source);
    let (winner, loser) = if it > et { (incoming, existing) } else { (existing, incoming) };

    let pick_str = |a: &Option<String>, b: &Option<String>| -> Option<String> {
        a.clone().or_else(|| b.clone())
    };
    let pick_f = |a: Option<f64>, b: Option<f64>| -> Option<f64> { a.or(b) };

    let mut extra = winner.extra.clone();
    if let (Some(w), Some(l)) = (extra.as_object_mut(), loser.extra.as_object()) {
        for (k, v) in l {
            w.entry(k.clone()).or_insert_with(|| v.clone());
        }
    }

    CanonicalProduct {
        id: winner.id.clone(),
        upc: pick_str(&winner.upc, &loser.upc),
        brand: if winner.brand.is_empty() { loser.brand.clone() } else { winner.brand.clone() },
        name: if winner.name.is_empty() { loser.name.clone() } else { winner.name.clone() },
        size_value: pick_f(winner.size_value, loser.size_value),
        size_unit: pick_str(&winner.size_unit, &loser.size_unit),
        category: pick_str(&winner.category, &loser.category),
        image_url: pick_str(&winner.image_url, &loser.image_url),
        source: winner.source.clone(),
        trust_score: et.max(it),
        extra,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sizes() {
        assert_eq!(parse_size("12 fl oz"), Some((12.0, "fl oz".into())));
        assert_eq!(parse_size("1.5L"), Some((1.5, "l".into())));
        assert_eq!(parse_size("750 ml"), Some((750.0, "ml".into())));
        assert_eq!(parse_size(""), None);
    }

    #[test]
    fn normalizes_brands() {
        assert_eq!(normalize_brand("Coca-Cola Co."), "coca cola");
        assert_eq!(normalize_brand("Acme, Inc."), "acme");
    }

    #[test]
    fn canonical_id_is_stable() {
        let a = canonical_id("Coke", "Classic", 12.0, "fl oz");
        let b = canonical_id("coke", "classic", 12.0, "fl oz");
        assert_eq!(a, b);
    }
}
