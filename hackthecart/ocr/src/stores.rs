//! Store-specific receipt parsers.
//!
//! Each parser handles the quirks of one chain's printed receipt format.
//! They all return a fully-populated `ParsedReceipt` or `None` to fall
//! back to the generic parser in `lib.rs`.

use crate::{ParsedReceipt, ReceiptItem, ReceiptParser};

/// Dispatch to a store-specific parser based on detected name.
pub fn try_store_specific(
    store: &str,
    text: &str,
    lines: &[String],
) -> Option<ParsedReceipt> {
    match store {
        "H-E-B" => Some(parse_heb(text, lines)),
        "Walmart" => Some(parse_walmart(text, lines)),
        "Kroger" => Some(parse_kroger(text, lines)),
        "Target" => Some(parse_target(text, lines)),
        "Costco" => Some(parse_costco(text, lines)),
        _ => None,
    }
}

fn base(text: &str, lines: &[String], store: &str) -> ParsedReceipt {
    let items = ReceiptParser::parse_items(lines);
    let (sub, tax, total) = ReceiptParser::parse_totals(lines);
    ParsedReceipt {
        store_name: Some(store.to_string()),
        store_address: None,
        transaction_date: None,
        items,
        subtotal_cents: sub,
        tax_cents: tax,
        total_cents: total,
        payment_method: None,
        loyalty_savings_cents: None,
        raw_text: text.to_string(),
        confidence: 0.85,
    }
}

/// HEB receipts: items often prefixed with department code, prices right-aligned.
pub fn parse_heb(text: &str, lines: &[String]) -> ParsedReceipt {
    let mut p = base(text, lines, "H-E-B");
    for item in &mut p.items {
        // HEB prefixes department codes like "PROD", "MEAT", "DAIRY"
        for dept in ["PROD", "MEAT", "DAIRY", "BAKE", "DELI", "GROC"] {
            if item.raw_line.to_uppercase().contains(dept) {
                item.department = Some(dept.to_string());
                break;
            }
        }
    }
    p
}

/// Walmart: TC# header, items with UPC, "ST#" / "OP#" footer.
pub fn parse_walmart(text: &str, lines: &[String]) -> ParsedReceipt {
    let mut p = base(text, lines, "Walmart");
    // Walmart prints UPC after item name on its own column
    let upc_re = regex::Regex::new(r"\b(\d{12})\b").unwrap();
    for item in &mut p.items {
        if let Some(c) = upc_re.captures(&item.raw_line) {
            item.sku_or_upc = Some(c[1].to_string());
        }
    }
    p
}

/// Kroger: includes Plus Card savings line per item.
pub fn parse_kroger(text: &str, lines: &[String]) -> ParsedReceipt {
    let mut p = base(text, lines, "Kroger");
    // Kroger savings come on lines following item with "SAVINGS" or "PC"
    let sav_re = regex::Regex::new(r"(?i)(?:savings|plus card).*?(\d+\.\d{2})").unwrap();
    for line in lines {
        if let Some(c) = sav_re.captures(line) {
            if let Some(cents) = ReceiptParser::parse_price(&c[1]) {
                if let Some(last) = p.items.last_mut() {
                    last.discounts.push(cents);
                }
            }
        }
    }
    p
}

/// Target: includes "T" tax flag suffix on items.
pub fn parse_target(text: &str, lines: &[String]) -> ParsedReceipt {
    base(text, lines, "Target")
}

/// Costco: items by item number, large quantities, member savings at bottom.
pub fn parse_costco(text: &str, lines: &[String]) -> ParsedReceipt {
    let mut p = base(text, lines, "Costco");
    // Costco prints item number (6-7 digits) before name
    let item_re = regex::Regex::new(r"^(\d{6,7})\s+").unwrap();
    for item in &mut p.items {
        if let Some(c) = item_re.captures(&item.raw_line) {
            item.sku_or_upc = Some(c[1].to_string());
        }
    }
    p
}
