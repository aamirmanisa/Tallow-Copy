// tests/canonical_matcher_test.tl
import hackthecart.import.canonical_matcher

fn main() {
    let raw = [
        RawSKU { store_id: "heb", store_sku_id: "1", upc: Some("0001"), raw_name: "Heb Whole Milk Gallon", raw_brand: Some("HEB"), raw_size: Some("1 gal"), raw_category: Some("dairy"), raw_price_cents: Some(399), source_url: "x", fetched_at: now() },
        RawSKU { store_id: "kroger", store_sku_id: "2", upc: Some("0001"), raw_name: "Kroger Whole Milk 1 Gallon", raw_brand: Some("Kroger"), raw_size: Some("1 gal"), raw_category: Some("dairy"), raw_price_cents: Some(389), source_url: "x", fetched_at: now() }
    ]

    let matched = match_to_canonical(raw)?
    if matched.len != 1 { print("FAIL: expected 1 canonical, got {matched.len}"); exit(1) }
    print("PASS: collapsed 2 raw → 1 canonical")
}
