use sha2::{Sha256, Digest};

/// Canonical product ID — sha256 hash of normalized product attributes
pub fn canonical_id(brand: &str, name: &str, size_value: f64, size_unit: &str) -> String {
    let normalized = format!(
        "{}|{}|{:.3}|{}",
        brand.trim().to_lowercase(),
        name.trim().to_lowercase(),
        size_value,
        size_unit.trim().to_lowercase()
    );
    let hash = Sha256::digest(normalized.as_bytes());
    hex::encode(hash)
}

pub fn normalize_brand(raw: &str) -> String {
    raw.trim()
        .trim_end_matches(" Inc")
        .trim_end_matches(" Inc.")
        .trim_end_matches(" LLC")
        .trim_end_matches(" Co")
        .trim_end_matches(" Co.")
        .trim_end_matches(" Corp")
        .trim_end_matches(" Corporation")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_inputs_same_id() {
        let a = canonical_id("Coca-Cola", "Classic", 12.0, "fl oz");
        let b = canonical_id("Coca-Cola", "Classic", 12.0, "fl oz");
        assert_eq!(a, b);
    }

    #[test]
    fn different_sizes_different_ids() {
        let a = canonical_id("Coca-Cola", "Classic", 12.0, "fl oz");
        let b = canonical_id("Coca-Cola", "Classic", 16.0, "fl oz");
        assert_ne!(a, b);
    }
}
