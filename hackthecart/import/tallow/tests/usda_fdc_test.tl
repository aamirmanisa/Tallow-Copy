// tests/usda_fdc_test.tl
import hackthecart.import.usda_fdc_importer

fn main() {
    let n = fill_nutrition_gaps(limit: 50)?
    print("PASS: filled {n} nutrition gaps from USDA")
}
