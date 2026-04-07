// tests/off_importer_test.tl
import hackthecart.import.off_importer

fn main() {
    let n = import_off_for_known_upcs(limit: 100)?
    if n == 0 { print("FAIL: imported 0"); exit(1) }
    print("PASS: enriched {n} products from OFF")
}
