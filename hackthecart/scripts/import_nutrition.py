#!/usr/bin/env python3
"""Import nutrition CSV from enrich_off.tl into canonical_products."""

import psycopg2
import psycopg2.extras
import sys
import time

DB = {
    "dbname": "hackthecart",
    "user": "hackthecart_app",
    "password": "ac57f5b879aeae4c4b29ad4184c19d80",
    "host": "127.0.0.1",
}

INPUT = sys.argv[1] if len(sys.argv) > 1 else "hackthecart/import/data/kroger_nutrition.csv"


def parse_float(s):
    try:
        return float(s) if s.strip() else None
    except (ValueError, TypeError):
        return None


def parse_int(s):
    try:
        return int(float(s)) if s.strip() else None
    except (ValueError, TypeError):
        return None


def main():
    t0 = time.time()
    conn = psycopg2.connect(**DB)
    cur = conn.cursor()

    with open(INPUT, "r", encoding="utf-8") as f:
        lines = f.readlines()

    # Skip header
    header = lines[0].strip()
    print(f"Header: {header}")
    data_lines = lines[1:]
    print(f"Data rows: {len(data_lines)}")

    updates = []
    found_nutrition = 0
    found_labels = 0

    for line in data_lines:
        parts = line.strip().split("|")
        if len(parts) < 15:
            continue

        idx, upc, name = parts[0], parts[1], parts[2]
        calories = parse_float(parts[3])
        protein = parse_float(parts[4])
        fat = parse_float(parts[5])
        carbs = parse_float(parts[6])
        sugar = parse_float(parts[7])
        sodium = parse_float(parts[8])
        fiber = parse_float(parts[9])
        nutriscore = parts[10].strip() if parts[10].strip() else None
        nova = parse_int(parts[11])
        allergens_str = parts[12].strip()
        labels_str = parts[13].strip()
        ingredients = parts[14].strip() if len(parts) > 14 else None

        allergens = [a.strip() for a in allergens_str.split(",") if a.strip()] if allergens_str else None
        labels = [l.strip() for l in labels_str.split(",") if l.strip()] if labels_str else None

        # Derive dietary tags from labels
        dietary_from_labels = set()
        if labels:
            label_map = {
                "organic": "organic", "gluten-free": "gluten_free", "no-gluten": "gluten_free",
                "vegan": "vegan", "vegetarian": "vegetarian", "kosher": "kosher", "halal": "halal",
                "sugar-free": "sugar_free", "no-sugar-added": "sugar_free",
                "low-sodium": "low_sodium", "reduced-sodium": "low_sodium",
                "whole-grain": "whole_grain", "non-gmo": "non_gmo", "no-gmo": "non_gmo",
                "dairy-free": "dairy_free", "lactose-free": "dairy_free",
                "nut-free": "nut_free", "no-preservatives": "natural",
                "high-protein": "high_protein", "keto": "keto", "low-carb": "keto",
                "fair-trade": "fair_trade",
            }
            for label in labels:
                for key, tag in label_map.items():
                    if key in label.lower():
                        dietary_from_labels.add(tag)

        has_nutrition = calories is not None
        if has_nutrition:
            found_nutrition += 1
        if dietary_from_labels:
            found_labels += 1

        updates.append((
            calories, protein, fat, carbs, sugar, sodium, fiber,
            nutriscore, nova,
            ingredients,
            allergens,
            list(dietary_from_labels) if dietary_from_labels else None,
            upc,
        ))

    print(f"Parsed {len(updates)} rows, {found_nutrition} with nutrition, {found_labels} with labels")

    # Batch update
    print("Updating database...")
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
            dietary_tags      = (
                SELECT array_agg(DISTINCT tag) FROM (
                    SELECT unnest(COALESCE(dietary_tags, ARRAY[]::text[])) AS tag
                    UNION
                    SELECT unnest(COALESCE(%s, ARRAY[]::text[])) AS tag
                ) sub WHERE tag IS NOT NULL
            )
        WHERE upc = %s
        """,
        updates,
        page_size=500,
    )
    conn.commit()

    elapsed = time.time() - t0
    print(f"\nDone in {elapsed:.1f}s")
    print(f"  Updated: {len(updates)} products")
    print(f"  With nutrition: {found_nutrition}")
    print(f"  With labels: {found_labels}")

    # Verify
    cur.execute("SELECT COUNT(*) FROM canonical_products WHERE calories_per_100g IS NOT NULL")
    print(f"  DB has nutrition: {cur.fetchone()[0]}")
    cur.execute("SELECT COUNT(*) FROM canonical_products WHERE allergens IS NOT NULL AND array_length(allergens, 1) > 0")
    print(f"  DB has allergens: {cur.fetchone()[0]}")
    cur.execute("SELECT COUNT(*) FROM canonical_products WHERE ingredients IS NOT NULL AND ingredients != ''")
    print(f"  DB has ingredients: {cur.fetchone()[0]}")

    cur.close()
    conn.close()


if __name__ == "__main__":
    main()
