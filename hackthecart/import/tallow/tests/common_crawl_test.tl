// tests/common_crawl_test.tl
import hackthecart.import.common_crawl_recipes

fn main() {
    let n = harvest_recipes(limit_warcs: 1)?
    if n == 0 { print("FAIL: no recipes"); exit(1) }
    print("PASS: harvested {n} recipes from Common Crawl")
}
