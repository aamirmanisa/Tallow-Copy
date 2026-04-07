//! hackthecart-ocr: parse OCR'd receipt text into structured data,
//! plus an in-process RapidOCR pipeline (PaddleOCR ONNX models).

use regex::Regex;
use serde::{Deserialize, Serialize};

pub mod stores;
pub mod validator;
pub mod rapidocr;

pub use rapidocr::{BoundingBox, OcrLine, RapidOcr, RapidOcrConfig};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ParsedReceipt {
    pub store_name: Option<String>,
    pub store_address: Option<String>,
    pub transaction_date: Option<String>,
    pub items: Vec<ReceiptItem>,
    pub subtotal_cents: Option<i64>,
    pub tax_cents: Option<i64>,
    pub total_cents: Option<i64>,
    pub payment_method: Option<String>,
    pub loyalty_savings_cents: Option<i64>,
    pub raw_text: String,
    pub confidence: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ReceiptItem {
    pub raw_line: String,
    pub item_name: String,
    pub quantity: Option<f64>,
    pub unit_price_cents: Option<i64>,
    pub total_price_cents: Option<i64>,
    pub sku_or_upc: Option<String>,
    pub discounts: Vec<i64>,
    pub department: Option<String>,
}

pub struct ReceiptParser;

impl ReceiptParser {
    /// Parse already-OCR'd text into a structured receipt.
    pub fn from_text(text: &str) -> ParsedReceipt {
        let lines: Vec<String> = text
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect();

        let store_name = Self::detect_store(text);

        if let Some(ref name) = store_name {
            if let Some(parsed) = stores::try_store_specific(name, text, &lines) {
                return parsed;
            }
        }

        let items = Self::parse_items(&lines);
        let (subtotal_cents, tax_cents, total_cents) = Self::parse_totals(&lines);
        let transaction_date = Self::parse_date(text);
        let payment_method = Self::parse_payment(&lines);
        let loyalty_savings_cents = Self::parse_loyalty(&lines);

        let confidence = Self::score_confidence(&items, total_cents, subtotal_cents);

        ParsedReceipt {
            store_name,
            store_address: None,
            transaction_date,
            items,
            subtotal_cents,
            tax_cents,
            total_cents,
            payment_method,
            loyalty_savings_cents,
            raw_text: text.to_string(),
            confidence,
        }
    }

    pub(crate) fn parse_items(lines: &[String]) -> Vec<ReceiptItem> {
        let price_re = Regex::new(r"(?P<name>.+?)\s+\$?(?P<price>\d+\.\d{2})\s*[A-Z]?\s*$").unwrap();
        let skip_re = Regex::new(r"(?i)^(subtotal|sub total|tax|total|change|cash|debit|credit|visa|mc|amex|tend|balance|savings|discount|loyalty|member)").unwrap();
        let upc_re = Regex::new(r"\b(\d{11,13})\b").unwrap();

        let mut items = Vec::new();
        for line in lines {
            if skip_re.is_match(line) {
                continue;
            }
            if let Some(caps) = price_re.captures(line) {
                let name = caps["name"].trim().to_string();
                if name.len() < 2 {
                    continue;
                }
                let total_price_cents = Self::parse_price(&caps["price"]);
                let sku_or_upc = upc_re
                    .captures(line)
                    .and_then(|c| c.get(1).map(|m| m.as_str().to_string()));

                items.push(ReceiptItem {
                    raw_line: line.clone(),
                    item_name: name,
                    quantity: None,
                    unit_price_cents: None,
                    total_price_cents,
                    sku_or_upc,
                    discounts: Vec::new(),
                    department: None,
                });
            }
        }
        items
    }

    pub(crate) fn detect_store(text: &str) -> Option<String> {
        let upper = text.to_uppercase();
        let candidates = [
            ("HEB", "H-E-B"),
            ("H-E-B", "H-E-B"),
            ("WALMART", "Walmart"),
            ("WAL-MART", "Walmart"),
            ("KROGER", "Kroger"),
            ("TARGET", "Target"),
            ("COSTCO", "Costco"),
            ("WHOLE FOODS", "Whole Foods"),
            ("TRADER JOE", "Trader Joe's"),
            ("SAFEWAY", "Safeway"),
            ("PUBLIX", "Publix"),
            ("ALDI", "Aldi"),
        ];
        for (needle, name) in candidates {
            if upper.contains(needle) {
                return Some(name.to_string());
            }
        }
        None
    }

    pub fn parse_price(s: &str) -> Option<i64> {
        let cleaned = s.trim().trim_start_matches('$').replace(',', "");
        let f: f64 = cleaned.parse().ok()?;
        Some((f * 100.0).round() as i64)
    }

    pub(crate) fn parse_totals(lines: &[String]) -> (Option<i64>, Option<i64>, Option<i64>) {
        let amount_re = Regex::new(r"\$?(\d+\.\d{2})").unwrap();
        let mut subtotal = None;
        let mut tax = None;
        let mut total = None;

        for line in lines {
            let lower = line.to_lowercase();
            let last_amount = amount_re
                .captures_iter(line)
                .last()
                .and_then(|c| Self::parse_price(&c[1]));

            if subtotal.is_none() && (lower.contains("subtotal") || lower.contains("sub total")) {
                subtotal = last_amount;
            } else if tax.is_none() && lower.contains("tax") && !lower.contains("taxable") {
                tax = last_amount;
            } else if total.is_none()
                && (lower.starts_with("total") || lower.contains(" total ") || lower == "total")
            {
                total = last_amount;
            }
        }
        (subtotal, tax, total)
    }

    fn parse_date(text: &str) -> Option<String> {
        let re = Regex::new(r"(\d{1,2}[/-]\d{1,2}[/-]\d{2,4})").unwrap();
        re.captures(text).map(|c| c[1].to_string())
    }

    fn parse_payment(lines: &[String]) -> Option<String> {
        for line in lines {
            let l = line.to_uppercase();
            for kw in ["VISA", "MASTERCARD", "AMEX", "DISCOVER", "DEBIT", "CASH", "EBT", "APPLE PAY", "GOOGLE PAY"] {
                if l.contains(kw) {
                    return Some(kw.to_string());
                }
            }
        }
        None
    }

    fn parse_loyalty(lines: &[String]) -> Option<i64> {
        let re = Regex::new(r"(?i)(savings|loyalty|member|discount).*?\$?(\d+\.\d{2})").unwrap();
        for line in lines {
            if let Some(c) = re.captures(line) {
                return Self::parse_price(&c[2]);
            }
        }
        None
    }

    fn score_confidence(items: &[ReceiptItem], total: Option<i64>, subtotal: Option<i64>) -> f64 {
        let mut score = 0.0;
        if !items.is_empty() {
            score += 0.4;
        }
        if total.is_some() {
            score += 0.3;
        }
        if subtotal.is_some() {
            score += 0.2;
        }
        if let (Some(st), Some(_)) = (subtotal, total) {
            let sum: i64 = items.iter().filter_map(|i| i.total_price_cents).sum();
            if (sum - st).abs() < 200 {
                score += 0.1;
            }
        }
        (score as f64).min(1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_price() {
        assert_eq!(ReceiptParser::parse_price("$3.41"), Some(341));
        assert_eq!(ReceiptParser::parse_price("12.00"), Some(1200));
    }

    #[test]
    fn parses_basic_receipt() {
        let text = "WALMART\nMILK 2%        3.49\nBREAD          2.99\nSUBTOTAL       6.48\nTAX            0.53\nTOTAL          7.01\nVISA";
        let r = ReceiptParser::from_text(text);
        assert_eq!(r.store_name.as_deref(), Some("Walmart"));
        assert_eq!(r.total_cents, Some(701));
        assert!(r.items.len() >= 2);
    }
}
