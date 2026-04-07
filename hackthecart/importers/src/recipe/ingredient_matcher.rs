//! Map raw ingredient text to canonical_products via fuzzy matching.

use super::extractor::RawIngredient;

pub struct IngredientMatcher {
    /// (canonical_id, normalized_name) pairs.
    catalog: Vec<(String, String)>,
}

impl IngredientMatcher {
    pub fn new(catalog: Vec<(String, String)>) -> Self {
        let catalog = catalog
            .into_iter()
            .map(|(id, name)| (id, normalize(&name)))
            .collect();
        Self { catalog }
    }

    /// Returns the canonical product id of the best match if Jaccard >= 0.5.
    pub fn match_ingredient(&self, ing: &RawIngredient) -> Option<String> {
        let q = normalize(&ing.item);
        if q.is_empty() {
            return None;
        }
        let q_tokens = tokenize(&q);
        let mut best: Option<(f64, &str)> = None;
        for (id, name) in &self.catalog {
            let s = jaccard(&q_tokens, &tokenize(name));
            if best.map_or(true, |(b, _)| s > b) {
                best = Some((s, id.as_str()));
            }
        }
        best.and_then(|(score, id)| if score >= 0.5 { Some(id.to_string()) } else { None })
    }
}

fn normalize(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() || c.is_whitespace() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn tokenize(s: &str) -> Vec<&str> {
    s.split_whitespace().filter(|t| t.len() > 1).collect()
}

fn jaccard(a: &[&str], b: &[&str]) -> f64 {
    if a.is_empty() && b.is_empty() {
        return 0.0;
    }
    let sa: std::collections::HashSet<&&str> = a.iter().collect();
    let sb: std::collections::HashSet<&&str> = b.iter().collect();
    let inter = sa.intersection(&sb).count() as f64;
    let union = sa.union(&sb).count() as f64;
    if union == 0.0 { 0.0 } else { inter / union }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_basic_flour() {
        let m = IngredientMatcher::new(vec![
            ("p1".into(), "All-Purpose Flour".into()),
            ("p2".into(), "Granulated Sugar".into()),
        ]);
        let ing = RawIngredient {
            raw_text: "2 cups all-purpose flour".into(),
            quantity: Some(2.0),
            unit: Some("cups".into()),
            item: "all-purpose flour".into(),
        };
        assert_eq!(m.match_ingredient(&ing).as_deref(), Some("p1"));
    }

    #[test]
    fn rejects_low_similarity() {
        let m = IngredientMatcher::new(vec![("p1".into(), "Granulated Sugar".into())]);
        let ing = RawIngredient {
            raw_text: "1 cup flour".into(),
            quantity: Some(1.0),
            unit: Some("cup".into()),
            item: "flour".into(),
        };
        assert_eq!(m.match_ingredient(&ing), None);
    }
}
