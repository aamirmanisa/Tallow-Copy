// hackthecart/import/tallow/substitution_engine.tl
//
// Walks the ingredient_substitution graph when a store is missing an
// ingredient, suggesting the best alternative by:
//   1. Cost savings (cheapest available substitute)
//   2. Quality score (closest flavor/texture match)
//   3. Dietary fit (respects user's dietary restrictions)
//
// Used by the basket optimizer to fill gaps: if Aldi doesn't have
// fresh basil, the engine suggests dried basil at 1/3 the cost with
// quality_score=0.80 and tags=['cost_saving','flavor_similar'].

import tallow.db
import tallow.log

struct Substitution {
    from_ingredient:  String,
    to_ingredient:    String,
    ratio_from:       f64,
    ratio_to:         f64,
    quality_score:    f64,
    tags:             []String,
    notes:            String?,
    estimated_price_cents: i64?,
    savings_cents:    i64?
}

struct SubstitutionRequest {
    ingredient_name:  String,
    store_id:         String,
    dietary_tags:     []String,   // ["dairy_free", "vegan"] — user's restrictions
    prefer_cost:      bool        // true = cheapest substitute; false = best quality
}

// Find the best substitution for an ingredient at a specific store
fn find_substitution(req: SubstitutionRequest) -> Result<Substitution?> {
    // Query the graph for all substitutions from this ingredient
    let subs = tallow.db.query(
        "SELECT
            s.from_ingredient, s.to_ingredient, s.ratio_from, s.ratio_to,
            s.quality_score, s.tags, s.notes,
            po.price_cents AS sub_price_cents
         FROM ingredient_substitution s
         LEFT JOIN canonical_product cp ON LOWER(cp.name) LIKE '%' || LOWER(s.to_ingredient) || '%'
         LEFT JOIN LATERAL (
            SELECT price_cents FROM price_observation
            WHERE canonical_id = cp.id AND store_id = $2
            ORDER BY observed_at DESC LIMIT 1
         ) po ON true
         WHERE LOWER(s.from_ingredient) = LOWER($1)
         ORDER BY
            CASE WHEN $3 THEN po.price_cents END ASC NULLS LAST,
            CASE WHEN NOT $3 THEN s.quality_score END DESC,
            s.quality_score DESC",
        [req.ingredient_name, req.store_id, req.prefer_cost]
    )?

    for sub_row in subs {
        let tags: []String = sub_row.get("tags")

        // Filter by dietary restrictions
        if req.dietary_tags.len > 0 {
            let matches_diet = req.dietary_tags.all { dt -> tags.contains(dt) }
            if !matches_diet { continue }
        }

        let sub_price = sub_row.get_opt::<i64>("sub_price_cents")

        // Get original ingredient price for savings calculation
        let orig_price = get_ingredient_price(req.ingredient_name, req.store_id)?

        let savings = match (orig_price, sub_price) {
            (Some(orig), Some(sub_p)) -> Some(orig - sub_p)
            _ -> None
        }

        return Ok(Some(Substitution {
            from_ingredient:       sub_row.get("from_ingredient"),
            to_ingredient:         sub_row.get("to_ingredient"),
            ratio_from:            sub_row.get("ratio_from"),
            ratio_to:              sub_row.get("ratio_to"),
            quality_score:         sub_row.get("quality_score"),
            tags:                  tags,
            notes:                 sub_row.get_opt("notes"),
            estimated_price_cents: sub_price,
            savings_cents:         savings
        }))
    }

    Ok(None)
}

// Find ALL substitutions for an ingredient (for UI dropdown: "Did you mean...")
fn find_all_substitutions(ingredient: String) -> Result<[]Substitution> {
    let rows = tallow.db.query(
        "SELECT from_ingredient, to_ingredient, ratio_from, ratio_to,
                quality_score, tags, notes
         FROM ingredient_substitution
         WHERE LOWER(from_ingredient) = LOWER($1)
         ORDER BY quality_score DESC",
        [ingredient]
    )?

    Ok(rows.map { row ->
        Substitution {
            from_ingredient:       row.get("from_ingredient"),
            to_ingredient:         row.get("to_ingredient"),
            ratio_from:            row.get("ratio_from"),
            ratio_to:              row.get("ratio_to"),
            quality_score:         row.get("quality_score"),
            tags:                  row.get("tags"),
            notes:                 row.get_opt("notes"),
            estimated_price_cents: None,
            savings_cents:         None
        }
    })
}

// Fill all missing ingredients in a basket using substitutions
fn fill_basket_gaps(
    missing_ingredients: []String,
    store_id: String,
    dietary_tags: []String
) -> Result<Map<String, Substitution?>> {
    var result: Map<String, Substitution?> = {}

    for ingredient in missing_ingredients {
        let sub = find_substitution(SubstitutionRequest {
            ingredient_name: ingredient,
            store_id:        store_id,
            dietary_tags:    dietary_tags,
            prefer_cost:     true
        })?
        result[ingredient] = sub

        if sub != None {
            let s = sub.unwrap()
            tallow.log.info(
                "substitution for '{ingredient}' at {store_id}: "
                "use '{s.to_ingredient}' (quality={s.quality_score}, "
                "savings=${s.savings_cents.unwrap_or(0)/100})"
            )
        } else {
            tallow.log.warn("no substitution found for '{ingredient}' at {store_id}")
        }
    }

    Ok(result)
}

fn get_ingredient_price(ingredient: String, store_id: String) -> Result<i64?> {
    let row = tallow.db.query_opt(
        "SELECT po.price_cents
         FROM canonical_product cp
         JOIN price_observation po ON po.canonical_id = cp.id
         WHERE LOWER(cp.name) LIKE '%' || LOWER($1) || '%'
           AND po.store_id = $2
         ORDER BY po.observed_at DESC
         LIMIT 1",
        [ingredient, store_id]
    )?
    Ok(row.map { r -> r.get("price_cents") })
}
