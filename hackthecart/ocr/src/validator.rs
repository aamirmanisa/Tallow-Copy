//! Ground-truth validation: cross-check receipt prices against scraped prices.
//!
//! Receipts are the source of truth — when a receipt disagrees with what the
//! scraper recorded, that's a "drift" event that should be logged and used
//! to nudge confidence scores in the provenance store.

use crate::{ParsedReceipt, ReceiptItem};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScrapedPrice {
    pub product_id: String,
    pub store: String,
    pub price_cents: i64,
    pub captured_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriftReport {
    pub product_id: String,
    pub item_name: String,
    pub store: String,
    pub scraped_cents: i64,
    pub receipt_cents: i64,
    pub delta_cents: i64,
    pub delta_pct: f64,
    pub severity: DriftSeverity,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum DriftSeverity {
    None,
    Minor,    // <5%
    Moderate, // 5-15%
    Major,    // >15%
}

pub struct Validator;

impl Validator {
    /// Compare a parsed receipt against the prices the scraper recorded.
    pub fn validate(receipt: &ParsedReceipt, scraped: &[ScrapedPrice]) -> Vec<DriftReport> {
        let mut reports = Vec::new();
        let store = receipt.store_name.clone().unwrap_or_default();

        for item in &receipt.items {
            let Some(receipt_cents) = item.total_price_cents else {
                continue;
            };
            // Match by fuzzy item name within the same store
            if let Some(s) = Self::match_item(item, &store, scraped) {
                let delta = receipt_cents - s.price_cents;
                let pct = (delta as f64 / s.price_cents.max(1) as f64) * 100.0;
                let severity = match pct.abs() {
                    p if p < 1.0 => DriftSeverity::None,
                    p if p < 5.0 => DriftSeverity::Minor,
                    p if p < 15.0 => DriftSeverity::Moderate,
                    _ => DriftSeverity::Major,
                };
                reports.push(DriftReport {
                    product_id: s.product_id.clone(),
                    item_name: item.item_name.clone(),
                    store: store.clone(),
                    scraped_cents: s.price_cents,
                    receipt_cents,
                    delta_cents: delta,
                    delta_pct: pct,
                    severity,
                });
            }
        }
        reports
    }

    fn match_item<'a>(
        item: &ReceiptItem,
        store: &str,
        scraped: &'a [ScrapedPrice],
    ) -> Option<&'a ScrapedPrice> {
        let needle = item.item_name.to_lowercase();
        scraped
            .iter()
            .filter(|s| s.store.eq_ignore_ascii_case(store))
            .find(|s| {
                let p = s.product_id.to_lowercase();
                needle.contains(&p) || p.contains(&needle)
            })
    }

    /// Convenience: drift events with severity >= Moderate that should
    /// trigger provenance updates.
    pub fn actionable(reports: &[DriftReport]) -> Vec<&DriftReport> {
        reports
            .iter()
            .filter(|r| {
                matches!(
                    r.severity,
                    DriftSeverity::Moderate | DriftSeverity::Major
                )
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ReceiptParser;

    #[test]
    fn detects_drift() {
        let text = "HEB\nMILK 2%       4.99\nTOTAL         4.99";
        let receipt = ReceiptParser::from_text(text);
        let scraped = vec![ScrapedPrice {
            product_id: "milk".to_string(),
            store: "H-E-B".to_string(),
            price_cents: 349,
            captured_at: "2026-04-01".to_string(),
        }];
        let reports = Validator::validate(&receipt, &scraped);
        assert!(!reports.is_empty());
        assert_eq!(reports[0].severity, DriftSeverity::Major);
    }
}
