#!/usr/bin/env python3
"""Fill gaps: fetch products missing nutrition from Kroger API by UPC.
Uses product detail endpoint: GET /v1/products/{upc}"""

import json
import os
import urllib.request
import urllib.error
import base64
import time
import psycopg2
from concurrent.futures import ThreadPoolExecutor, as_completed

CLIENT_ID = os.environ.get("KROGER_CLIENT_ID", "")
CLIENT_SECRET = os.environ.get("KROGER_CLIENT_SECRET", "")
LOCATION_ID = "03400397"
API_BASE = "https://api.kroger.com/v1"

DB = {
    "dbname": "hackthecart",
    "user": "hackthecart_app",
    "password": "ac57f5b879aeae4c4b29ad4184c19d80",
    "host": "127.0.0.1",
}

MAX_WORKERS = 20


def get_token():
    creds = base64.b64encode(f"{CLIENT_ID}:{CLIENT_SECRET}".encode()).decode()
    req = urllib.request.Request(
        f"{API_BASE}/connect/oauth2/token",
        data="grant_type=client_credentials&scope=product.compact".encode(),
        headers={"Content-Type": "application/x-www-form-urlencoded", "Authorization": f"Basic {creds}"},
    )
    return json.loads(urllib.request.urlopen(req, timeout=15).read())["access_token"]


def fetch_product(token, upc):
    """Fetch single product by UPC. Kroger wants filter.locationId too."""
    url = f"{API_BASE}/products?filter.productId={upc}&filter.locationId={LOCATION_ID}&filter.limit=1"
    req = urllib.request.Request(url, headers={"Authorization": f"Bearer {token}", "Accept": "application/json"})
    try:
        resp = urllib.request.urlopen(req, timeout=15)
        data = json.loads(resp.read())
        products = data.get("data", [])
        return products[0] if products else None
    except Exception:
        return None


def extract_fields(p):
    """Extract nutrition + metadata from Kroger product."""
    if not p:
        return None

    upc = p.get("upc", "")
    snap = p.get("snapEligible", False)
    organic = p.get("organicClaimName", "NO") == "YES"
    non_gmo = p.get("nonGmoClaimName", "") not in ("NO NON-GMO CLAIM", "NO", "")
    declarations = p.get("manufacturerDeclarations") or []
    allergen_list = p.get("allergens") or []
    allergens = [a.get("name", "") for a in allergen_list if a.get("name")]
    categories = p.get("categories") or []
    category = categories[0] if categories else ""
    aisles = p.get("aisleLocations") or []
    aisle = aisles[0].get("description", "") if aisles else ""
    items = p.get("items") or []
    size = items[0].get("size", "") if items else ""
    name = p.get("description", "")
    brand = p.get("brand", "")
    country = p.get("countryOrigin", "")
    rr = p.get("ratingsAndReviews") or {}

    # Nutrition
    cal = pro = fat = carbs = sugar = sodium = fiber = chol = None
    ingredients = ""
    for ni in (p.get("nutritionInformation") or []):
        ing = ni.get("ingredientStatement", "")
        if ing:
            ingredients = ing
        for n in (ni.get("nutrients") or []):
            code = n.get("code", "")
            qty = n.get("quantity")
            if code == "ENER-": cal = qty
            elif code == "PRO-": pro = qty
            elif code == "FAT": fat = qty
            elif code == "CHO-": carbs = qty
            elif code == "SUGAR": sugar = qty
            elif code == "NA": sodium = qty
            elif code == "FIBTSW": fiber = qty
            elif code == "CHOL-": chol = qty

    # Tags
    tags = set()
    if organic: tags.add("organic")
    if non_gmo: tags.add("non_gmo")
    for d in [x.lower() for x in declarations]:
        if "kosher" in d: tags.add("kosher")
        if "halal" in d: tags.add("halal")
        if "gluten" in d and "free" in d: tags.add("gluten_free")
        if "vegan" in d: tags.add("vegan")
        if "vegetarian" in d: tags.add("vegetarian")
    nl = name.lower()
    if "sugar free" in nl or "sugar-free" in nl or "zero sugar" in nl: tags.add("sugar_free")
    if "low sodium" in nl or "reduced sodium" in nl: tags.add("low_sodium")
    if "whole grain" in nl or "whole wheat" in nl: tags.add("whole_grain")
    if "dairy free" in nl or "dairy-free" in nl: tags.add("dairy_free")
    if "keto" in nl: tags.add("keto")
    if "high protein" in nl: tags.add("high_protein")
    if "plant based" in nl or "plant-based" in nl: tags.add("vegan")

    desc = f"{brand} {name}, {size}. {category}." if size else f"{brand} {name}. {category}."

    return {
        "upc": upc, "snap": snap, "cal": cal, "pro": pro, "fat": fat,
        "carbs": carbs, "sugar": sugar, "sodium": sodium, "fiber": fiber,
        "ingredients": ingredients or None, "allergens": allergens or None,
        "tags": list(tags) or None, "desc": desc, "category": category,
    }


def main():
    t0 = time.time()
    conn = psycopg2.connect(**DB)
    cur = conn.cursor()

    # Get UPCs missing nutrition
    cur.execute("""
        SELECT upc FROM canonical_products
        WHERE upc IS NOT NULL AND upc != '' AND calories_per_100g IS NULL
        ORDER BY id
    """)
    upcs = [r[0] for r in cur.fetchall()]
    print(f"Products missing nutrition: {len(upcs)}")

    if not upcs:
        print("Nothing to do!")
        return

    # Process in batches of 1000 (re-auth every batch to avoid token expiry)
    total_found = 0
    total_updated = 0
    batch_size = 1000

    for batch_start in range(0, len(upcs), batch_size):
        batch = upcs[batch_start:batch_start + batch_size]
        token = get_token()

        print(f"Batch {batch_start//batch_size + 1}: fetching {len(batch)} products ({MAX_WORKERS} concurrent)...")

        futures = {}
        with ThreadPoolExecutor(max_workers=MAX_WORKERS) as pool:
            for upc in batch:
                f = pool.submit(fetch_product, token, upc)
                futures[f] = upc

        batch_found = 0
        for f in as_completed(futures):
            upc = futures[f]
            product = f.result()
            fields = extract_fields(product)
            if fields and fields["cal"] is not None:
                batch_found += 1
                cur.execute("""
                    UPDATE canonical_products SET
                        calories_per_100g = COALESCE(%s, calories_per_100g),
                        protein_per_100g  = COALESCE(%s, protein_per_100g),
                        fat_per_100g      = COALESCE(%s, fat_per_100g),
                        carbs_per_100g    = COALESCE(%s, carbs_per_100g),
                        sugar_per_100g    = COALESCE(%s, sugar_per_100g),
                        sodium_per_100g   = COALESCE(%s, sodium_per_100g),
                        fiber_per_100g    = COALESCE(%s, fiber_per_100g),
                        ingredients       = COALESCE(%s, ingredients),
                        allergens         = COALESCE(%s, allergens),
                        snap_eligible     = %s,
                        description       = COALESCE(%s, description),
                        dietary_tags      = (
                            SELECT array_agg(DISTINCT tag) FROM (
                                SELECT unnest(COALESCE(dietary_tags, ARRAY[]::text[])) AS tag
                                UNION SELECT unnest(COALESCE(%s, ARRAY[]::text[])) AS tag
                            ) sub WHERE tag IS NOT NULL
                        )
                    WHERE upc = %s
                """, (
                    fields["cal"], fields["pro"], fields["fat"], fields["carbs"],
                    fields["sugar"], fields["sodium"], fields["fiber"],
                    fields["ingredients"], fields["allergens"],
                    fields["snap"], fields["desc"], fields["tags"], upc,
                ))
                total_updated += 1
            elif fields:
                # No nutrition but update other fields
                cur.execute("""
                    UPDATE canonical_products SET
                        ingredients = COALESCE(%s, ingredients),
                        allergens   = COALESCE(%s, allergens),
                        snap_eligible = %s,
                        description = COALESCE(%s, description),
                        dietary_tags = (
                            SELECT array_agg(DISTINCT tag) FROM (
                                SELECT unnest(COALESCE(dietary_tags, ARRAY[]::text[])) AS tag
                                UNION SELECT unnest(COALESCE(%s, ARRAY[]::text[])) AS tag
                            ) sub WHERE tag IS NOT NULL
                        )
                    WHERE upc = %s
                """, (
                    fields["ingredients"], fields["allergens"],
                    fields["snap"], fields["desc"], fields["tags"], upc,
                ))

        conn.commit()
        total_found += batch_found
        elapsed = time.time() - t0
        print(f"  Found nutrition: {batch_found}/{len(batch)}, total so far: {total_found}, time: {elapsed:.0f}s")

    # Final stats
    cur.execute("SELECT COUNT(*) FROM canonical_products WHERE calories_per_100g IS NOT NULL")
    final_nutrition = cur.fetchone()[0]
    cur.execute("SELECT COUNT(*) FROM canonical_products WHERE ingredients IS NOT NULL AND ingredients != ''")
    final_ingredients = cur.fetchone()[0]
    cur.execute("SELECT COUNT(*) FROM canonical_products WHERE dietary_tags IS NOT NULL AND array_length(dietary_tags, 1) > 0")
    final_tags = cur.fetchone()[0]

    elapsed = time.time() - t0
    print(f"\nDONE in {elapsed:.0f}s")
    print(f"  New nutrition found: {total_found}")
    print(f"  DB total with nutrition: {final_nutrition}/26970")
    print(f"  DB total with ingredients: {final_ingredients}/26970")
    print(f"  DB total with tags: {final_tags}/26970")

    cur.close()
    conn.close()


if __name__ == "__main__":
    main()
