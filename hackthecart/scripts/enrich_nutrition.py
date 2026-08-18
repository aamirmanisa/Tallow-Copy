#!/usr/bin/env python3
"""
Enrich Kroger products with nutrition data from Open Food Facts (by UPC).
Adds: calories, protein, fat, carbs, sugar, sodium, fiber, nutriscore,
      ingredients, allergens, and enhanced dietary tags.

Rate limit: ~1 req/sec to be polite to OFF servers.
"""

import psycopg2
import psycopg2.extras
import json
import urllib.request
import urllib.error
import time
import sys
import re

DB = {
    "dbname": "hackthecart",
    "user": "hackthecart_app",
    "password": "ac57f5b879aeae4c4b29ad4184c19d80",
    "host": "127.0.0.1",
}

OFF_BASE = "https://world.openfoodfacts.org/api/v2/product"
OFF_FIELDS = "product_name,nutriscore_grade,nova_group,nutriments,allergens_tags,ingredients_text,categories_tags,labels_tags"
BATCH_SIZE = 200
RATE_LIMIT = 0.35  # seconds between requests (< 3 req/sec)

# Columns we need in the DB
NUTRITION_COLUMNS = {
    "calories_per_100g": "real",
    "protein_per_100g": "real",
    "fat_per_100g": "real",
    "carbs_per_100g": "real",
    "sugar_per_100g": "real",
    "sodium_per_100g": "real",
    "fiber_per_100g": "real",
    "nutriscore": "text",
    "nova_group": "integer",
    "ingredients": "text",
    "allergens": "text[]",
}


def ensure_columns(conn):
    """Add nutrition columns if they don't exist."""
    cur = conn.cursor()
    for col, typ in NUTRITION_COLUMNS.items():
        cur.execute(f"""
            DO $$ BEGIN
                ALTER TABLE canonical_products ADD COLUMN {col} {typ};
            EXCEPTION WHEN duplicate_column THEN NULL;
            END $$;
        """)
    conn.commit()
    cur.close()
    print(f"Ensured {len(NUTRITION_COLUMNS)} nutrition columns exist")


def fetch_off(upc):
    """Fetch product data from Open Food Facts by UPC."""
    # OFF expects UPCs without leading zeros for some, with for others
    # Try the UPC as-is first
    url = f"{OFF_BASE}/{upc}.json?fields={OFF_FIELDS}"
    try:
        req = urllib.request.Request(url, headers={"User-Agent": "HackTheCart/1.0 (hackthecart.com)"})
        resp = urllib.request.urlopen(req, timeout=10)
        data = json.loads(resp.read())
        if data.get("status") == 1:
            return data.get("product", {})
    except (urllib.error.HTTPError, urllib.error.URLError, json.JSONDecodeError, Exception):
        pass
    return None


def extract_dietary_from_off(product):
    """Extract dietary tags from OFF labels and categories."""
    tags = set()
    labels = [l.lower() for l in product.get("labels_tags", [])]
    cats = [c.lower() for c in product.get("categories_tags", [])]
    ingredients = (product.get("ingredients_text") or "").lower()

    label_map = {
        "en:organic": "organic",
        "en:gluten-free": "gluten_free",
        "en:no-gluten": "gluten_free",
        "en:vegan": "vegan",
        "en:vegetarian": "vegetarian",
        "en:kosher": "kosher",
        "en:halal": "halal",
        "en:sugar-free": "sugar_free",
        "en:no-sugar-added": "sugar_free",
        "en:low-sodium": "low_sodium",
        "en:reduced-sodium": "low_sodium",
        "en:whole-grain": "whole_grain",
        "en:non-gmo": "non_gmo",
        "en:no-gmo": "non_gmo",
        "en:dairy-free": "dairy_free",
        "en:lactose-free": "dairy_free",
        "en:nut-free": "nut_free",
        "en:no-preservatives": "natural",
        "en:no-artificial-flavors": "natural",
        "en:high-protein": "high_protein",
        "en:keto": "keto",
        "en:low-carb": "keto",
        "en:fair-trade": "fair_trade",
    }

    for label in labels:
        if label in label_map:
            tags.add(label_map[label])

    # Infer from categories
    for cat in cats:
        if "organic" in cat:
            tags.add("organic")
        if "gluten-free" in cat:
            tags.add("gluten_free")
        if "vegan" in cat:
            tags.add("vegan")

    # Infer from ingredients
    if ingredients:
        if "whole wheat" in ingredients or "whole grain" in ingredients:
            tags.add("whole_grain")

    return list(tags)


def extract_allergens(product):
    """Extract allergens from OFF data."""
    raw = product.get("allergens_tags", [])
    cleaned = []
    for a in raw:
        # "en:milk" -> "milk"
        name = a.split(":")[-1] if ":" in a else a
        name = name.replace("-", " ").strip()
        if name:
            cleaned.append(name)
    return cleaned


def main():
    t0 = time.time()
    print("Connecting to database...")
    conn = psycopg2.connect(**DB)
    conn.autocommit = False

    # Ensure columns exist (needs superuser — run separately if this fails)
    try:
        ensure_columns(conn)
    except Exception as e:
        print(f"  Column creation failed (run as postgres): {e}")
        print("  Continuing — columns may already exist")
        conn.rollback()

    cur = conn.cursor()

    # Get all products with UPCs that don't yet have nutrition data
    cur.execute("""
        SELECT id, upc, name, dietary_tags
        FROM canonical_products
        WHERE upc IS NOT NULL AND upc != ''
          AND calories_per_100g IS NULL
        ORDER BY id
    """)
    products = cur.fetchall()
    total = len(products)
    print(f"Products to enrich: {total}")

    found = 0
    not_found = 0
    errors = 0
    tags_improved = 0
    updates = []

    for i, (pid, upc, name, existing_tags) in enumerate(products):
        # Rate limit
        time.sleep(RATE_LIMIT)

        try:
            product = fetch_off(upc)

            if not product:
                # Try stripping leading zeros
                stripped = upc.lstrip("0")
                if stripped != upc and len(stripped) >= 8:
                    time.sleep(RATE_LIMIT)
                    product = fetch_off(stripped)

            if product:
                n = product.get("nutriments", {})
                calories = n.get("energy-kcal_100g")
                protein = n.get("proteins_100g")
                fat = n.get("fat_100g")
                carbs = n.get("carbohydrates_100g")
                sugar = n.get("sugars_100g")
                sodium = n.get("sodium_100g")
                fiber = n.get("fiber_100g")
                nutriscore = product.get("nutriscore_grade")
                nova = product.get("nova_group")
                ingredients_text = product.get("ingredients_text") or None
                allergens = extract_allergens(product)

                # Merge dietary tags (existing + OFF-derived)
                off_tags = extract_dietary_from_off(product)
                merged_tags = list(set((existing_tags or []) + off_tags))

                if len(merged_tags) > len(existing_tags or []):
                    tags_improved += 1

                # Only count as "found" if we got at least calories
                has_nutrition = calories is not None

                updates.append((
                    calories, protein, fat, carbs, sugar, sodium, fiber,
                    nutriscore, nova,
                    ingredients_text if ingredients_text else None,
                    allergens if allergens else None,
                    merged_tags if merged_tags else None,
                    pid
                ))

                if has_nutrition:
                    found += 1
                else:
                    not_found += 1
            else:
                not_found += 1

        except Exception as e:
            errors += 1
            if errors <= 5:
                print(f"  ERROR on {upc} ({name[:40]}): {e}", file=sys.stderr)

        # Batch update every BATCH_SIZE
        if len(updates) >= BATCH_SIZE:
            _flush_updates(conn, updates)
            updates = []

        # Progress
        if (i + 1) % 100 == 0:
            elapsed = time.time() - t0
            rate = (i + 1) / elapsed
            eta = (total - i - 1) / rate if rate > 0 else 0
            print(f"  {i+1:>6}/{total}  found={found}  miss={not_found}  "
                  f"tags+={tags_improved}  err={errors}  "
                  f"({rate:.1f}/s, ETA {eta/60:.0f}m)")

    # Final flush
    if updates:
        _flush_updates(conn, updates)

    elapsed = time.time() - t0
    print(f"\nDone in {elapsed:.0f}s ({elapsed/60:.1f}m)")
    print(f"  Found nutrition: {found}")
    print(f"  Not in OFF:      {not_found}")
    print(f"  Tags improved:   {tags_improved}")
    print(f"  Errors:          {errors}")
    print(f"  Hit rate:        {found*100//(found+not_found) if (found+not_found) else 0}%")

    cur.close()
    conn.close()


def _flush_updates(conn, updates):
    cur = conn.cursor()
    psycopg2.extras.execute_batch(
        cur,
        """
        UPDATE canonical_products SET
            calories_per_100g = COALESCE(%s, calories_per_100g),
            protein_per_100g  = COALESCE(%s, protein_per_100g),
            fat_per_100g      = COALESCE(%s, fat_per_100g),
            carbs_per_100g    = COALESCE(%s, carbs_per_100g),
            sugar_per_100g    = COALESCE(%s, sugar_per_100g),
            sodium_per_100g   = COALESCE(%s, sodium_per_100g),
            fiber_per_100g    = COALESCE(%s, fiber_per_100g),
            nutriscore        = COALESCE(%s, nutriscore),
            nova_group        = COALESCE(%s, nova_group),
            ingredients       = COALESCE(%s, ingredients),
            allergens         = COALESCE(%s, allergens),
            dietary_tags      = COALESCE(%s, dietary_tags)
        WHERE id = %s
        """,
        updates,
        page_size=BATCH_SIZE,
    )
    cur.close()
    conn.commit()


if __name__ == "__main__":
    main()
