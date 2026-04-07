// tests/wikidata_test.tl
import hackthecart.import.wikidata_synonyms

fn main() {
    let n = harvest_food_synonyms()?
    if n < 100 { print("FAIL: only {n}"); exit(1) }
    print("PASS: imported {n} wikidata synonyms")
}
