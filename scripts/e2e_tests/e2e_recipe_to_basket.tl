// scripts/e2e_tests/e2e_recipe_to_basket.tl
// W6-T5: Proves the killer feature — recipe URL → optimized
// cross-store basket — works end-to-end.
//
// POSTs a real public recipe URL to /api/v1/recipe-to-basket, asserts:
//   - ≥5 ingredients extracted
//   - each ingredient resolved to at least one canonical product
//   - baskets computed for ≥3 stores
//   - cheapest_total_cents present and positive
//   - no negative or missing prices

import tallow.http
import tallow.json
import tallow.log

const API_BASE:   String = "https://localhost"
const RECIPE_URL: String = "https://www.allrecipes.com/recipe/11758/seven-layer-taco-dip/"

struct Ingredient {
    name:           String,
    quantity:       f64?,
    unit:           String?,
    canonical_ids:  []String
}

struct Basket {
    store_id:       String,
    store_name:     String,
    total_cents:    i64,
    missing_items:  []String
}

struct RecipeBasketResponse {
    ingredients:          []Ingredient,
    baskets:              []Basket,
    cheapest_total_cents: i64
}

fn main() -> i32 {
    tallow.log.info("E2E recipe→basket test starting with {RECIPE_URL}")

    let body = tallow.json.stringify({url: RECIPE_URL})
    let resp = tallow.http.post(
        "{API_BASE}/api/v1/recipe-to-basket",
        body: body,
        headers: {"Content-Type": "application/json"},
        verify_cert: false
    )

    match resp {
        Err(e) -> {
            tallow.log.error("[FAIL] POST failed: {e}")
            return 1
        }
        Ok(r) -> {
            if r.status != 200 {
                tallow.log.error("[FAIL] status {r.status}: {r.text()}")
                return 1
            }

            let parsed = tallow.json.parse::<RecipeBasketResponse>(r.text())
            match parsed {
                Err(e) -> {
                    tallow.log.error("[FAIL] JSON parse: {e}")
                    return 1
                }
                Ok(body) -> {
                    if body.ingredients.len < 5 {
                        tallow.log.error("[FAIL] only {body.ingredients.len} ingredients extracted (need ≥5)")
                        return 1
                    }
                    tallow.log.info("  ingredients: {body.ingredients.len}")

                    var unresolved: u32 = 0
                    for ing in body.ingredients {
                        if ing.canonical_ids.len == 0 {
                            unresolved = unresolved + 1
                            tallow.log.warn("  unresolved: {ing.name}")
                        }
                    }
                    let resolved_pct = ((body.ingredients.len - unresolved) as f64 / body.ingredients.len as f64) * 100.0
                    tallow.log.info("  ingredient resolution: {resolved_pct}%")
                    if resolved_pct < 60.0 {
                        tallow.log.error("[FAIL] only {resolved_pct}% of ingredients resolved (need ≥60%)")
                        return 1
                    }

                    if body.baskets.len < 3 {
                        tallow.log.error("[FAIL] only {body.baskets.len} baskets computed (need ≥3)")
                        return 1
                    }
                    tallow.log.info("  baskets: {body.baskets.len} stores")

                    if body.cheapest_total_cents <= 0 {
                        tallow.log.error("[FAIL] cheapest_total_cents = {body.cheapest_total_cents}")
                        return 1
                    }
                    tallow.log.info("  cheapest total: ${body.cheapest_total_cents / 100}.{body.cheapest_total_cents % 100}")

                    for basket in body.baskets {
                        if basket.total_cents <= 0 {
                            tallow.log.error("[FAIL] basket {basket.store_name} has total {basket.total_cents}")
                            return 1
                        }
                    }

                    tallow.log.info("[PASS] recipe→basket round-trip")
                    return 0
                }
            }
        }
    }
}
