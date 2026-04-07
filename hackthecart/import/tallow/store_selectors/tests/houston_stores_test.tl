// tests/houston_stores_test.tl
import hackthecart.import.store_selectors.houston_stores

fn main() {
    let stores = ALL_HOUSTON_STORES
    if stores.len != 12 { print("FAIL: expected 12 got {stores.len}"); exit(1) }
    for s in stores {
        if s.zip_default != "77406" { print("FAIL: {s.name} zip"); exit(1) }
        if s.sitemap_url.len == 0   { print("FAIL: {s.name} sitemap"); exit(1) }
    }
    print("PASS: 12 houston stores valid")
}
