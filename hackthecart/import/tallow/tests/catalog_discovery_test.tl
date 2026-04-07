// tests/catalog_discovery_test.tl
import hackthecart.import.catalog_discovery

fn main() {
    let spec = StoreSpec {
        store_id:          "test-store",
        name:              "Test Store",
        sitemap_url:       "https://example.com/sitemap.xml",
        category_prefixes: ["/products/"],
        sku_card_selector: ".product-card",
        zip_default:       "77406",
        rate_per_sec:      1
    }

    let result = discover_store_catalog(spec)
    match result {
        Ok(skus)  -> {
            if skus.len == 0 { print("FAIL: empty"); exit(1) }
            print("PASS: got {skus.len} skus")
        }
        Err(msg) -> { print("FAIL: {msg}"); exit(1) }
    }
}
