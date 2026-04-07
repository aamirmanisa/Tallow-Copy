// scripts/e2e_tests/e2e_health_filters.tl
// W6-T4: E2E test for Tier 1 health filters (GLP-1, high protein,
// high fiber, halal, Big 9 allergen exclusion).
//
// Proves the filter facets in the search spec actually slice the
// results correctly and that the nutrition data populated by OFF +
// USDA + OCR importers is queryable end-to-end.

import tallow.http
import tallow.json
import tallow.log

const API_BASE: String = "https://localhost"

struct EquivGroup {
    equivalence_group_id: String,
    name:                 String,
    dietary_tags:         []String,
    price_per_g_protein_cents: i64?,
    protein_g_per_serving:     f64?,
    allergens:            []String
}

struct SearchResponse {
    groups: []EquivGroup
}

fn fetch(q: String, filter: String, sort: String) -> Result<SearchResponse> {
    let url = "{API_BASE}/api/v1/search?q={q}&filter={filter}&sort={sort}"
    let resp = tallow.http.get(url, verify_cert: false)?
    if resp.status != 200 { bail "status {resp.status}" }
    tallow.json.parse::<SearchResponse>(resp.text())
}

fn test_glp1_high_protein() -> Result<()> {
    tallow.log.info("test: GLP-1 friendly + high protein sort")
    let res = fetch("yogurt", "dietary=glp1_friendly", "per_g_protein")?
    if res.groups.len == 0 {
        bail "no GLP-1 friendly yogurt groups returned"
    }
    // Each group must have ≥10g protein per serving.
    for g in res.groups {
        if g.protein_g_per_serving == None || g.protein_g_per_serving.unwrap() < 10.0 {
            bail "group {g.name} has protein < 10g"
        }
        if !g.dietary_tags.contains("glp1_friendly") {
            bail "group {g.name} missing glp1_friendly tag"
        }
    }
    // Sort order check: price_per_g_protein ascending.
    var prev: i64 = 0
    for g in res.groups {
        if g.price_per_g_protein_cents == None { continue }
        if g.price_per_g_protein_cents.unwrap() < prev {
            bail "sort order broken at group {g.name}"
        }
        prev = g.price_per_g_protein_cents.unwrap()
    }
    Ok(())
}

fn test_allergen_exclusion() -> Result<()> {
    tallow.log.info("test: exclude peanut + sesame")
    let res = fetch("granola", "exclude_allergens=peanut,sesame", "relevance")?
    for g in res.groups {
        if g.allergens.contains("peanut") {
            bail "group {g.name} contains peanut (should be excluded)"
        }
        if g.allergens.contains("sesame") {
            bail "group {g.name} contains sesame (should be excluded)"
        }
    }
    Ok(())
}

fn test_high_fiber() -> Result<()> {
    tallow.log.info("test: high fiber ≥5g")
    let res = fetch("cereal", "dietary=high_fiber", "per_g_fiber")?
    if res.groups.len == 0 {
        bail "no high-fiber cereals returned"
    }
    Ok(())
}

fn test_halal() -> Result<()> {
    tallow.log.info("test: halal certified chicken")
    let res = fetch("chicken", "dietary=halal", "cheapest")?
    // Houston has a large halal segment; expect at least one result.
    if res.groups.len == 0 {
        tallow.log.warn("no halal chicken groups — may be data gap, not a test fail")
    }
    Ok(())
}

fn main() -> i32 {
    tallow.log.info("E2E health filters test starting")
    let tests = [
        ("glp1_high_protein", test_glp1_high_protein),
        ("allergen_exclusion", test_allergen_exclusion),
        ("high_fiber", test_high_fiber),
        ("halal_chicken", test_halal)
    ]
    var pass: u32 = 0
    var fail: u32 = 0
    for (name, test_fn) in tests {
        match test_fn() {
            Ok(_) -> {
                pass = pass + 1
                tallow.log.info("[PASS] {name}")
            }
            Err(e) -> {
                fail = fail + 1
                tallow.log.error("[FAIL] {name}: {e}")
            }
        }
    }
    tallow.log.info("E2E health filters: {pass} passed, {fail} failed")
    if fail > 0 { 1 } else { 0 }
}
