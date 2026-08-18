#!/usr/bin/env python3
"""
Enrich 26,137 Kroger canonical_products with:
  1. SNAP eligibility fix (food = true, non-food = false)
  2. Dietary tags auto-detection from name/category
  3. Size parsing from product names
  4. Description generation

Run: python3 enrich_products.py
"""

import re
import psycopg2
import psycopg2.extras
import time
import sys

DB_CONFIG = {
    "dbname": "hackthecart",
    "user": "hackthecart_app",
    "password": "ac57f5b879aeae4c4b29ad4184c19d80",
    "host": "127.0.0.1",
    "port": "5432",
}

BATCH_SIZE = 500

# ---------------------------------------------------------------------------
# 1. SNAP: non-food keywords (case-insensitive match against name)
# ---------------------------------------------------------------------------
SNAP_EXCLUDE_NAME_KEYWORDS = [
    "beer", "wine", "vodka", "whiskey", "rum", "tequila", "bourbon",
    "liquor", "alcohol", "cigarette", "tobacco",
    "vitamin", "supplement",
    "cosmetic", "beauty", "makeup", "lipstick", "mascara",
    "shampoo", "conditioner", "lotion", "deodorant",
    "toothpaste", "mouthwash",
    "pet food", "dog food", "cat food", "kitty litter",
    "trash bag", "paper towel", "toilet paper",
    "dish soap", "laundry", "detergent", "bleach", "cleaner", "sponge",
    "light bulb", "battery", "candle", "greeting card",
]

SNAP_EXCLUDE_CATEGORY_KEYWORDS = [
    "beauty", "cosmetic", "pet", "household", "tobacco", "alcohol",
]

# Pre-compile a single regex for SNAP name exclusion
_snap_name_pattern = re.compile(
    "|".join(re.escape(k) for k in SNAP_EXCLUDE_NAME_KEYWORDS),
    re.IGNORECASE,
)
_snap_cat_pattern = re.compile(
    "|".join(re.escape(k) for k in SNAP_EXCLUDE_CATEGORY_KEYWORDS),
    re.IGNORECASE,
)

# ---------------------------------------------------------------------------
# 2. Dietary tag detectors
# ---------------------------------------------------------------------------
def _detect_dietary_tags(name_lower, category_lower):
    tags = []

    # organic
    if "organic" in name_lower or category_lower == "organic":
        tags.append("organic")

    # gluten_free
    if "gluten free" in name_lower or "gluten-free" in name_lower:
        tags.append("gluten_free")

    # vegan
    if "vegan" in name_lower or "plant based" in name_lower or "plant-based" in name_lower:
        tags.append("vegan")

    # vegetarian — "veggie" but not "veggie burger" unless also "plant"
    if "vegetarian" in name_lower:
        tags.append("vegetarian")
    elif "veggie" in name_lower:
        if "plant" in name_lower or "burger" not in name_lower:
            tags.append("vegetarian")

    # kosher
    if "kosher" in name_lower:
        tags.append("kosher")

    # halal
    if "halal" in name_lower:
        tags.append("halal")

    # sugar_free
    if any(k in name_lower for k in ("sugar free", "sugar-free", "zero sugar", "no sugar")):
        tags.append("sugar_free")

    # low_sodium
    if any(k in name_lower for k in ("low sodium", "reduced sodium", "no salt")):
        tags.append("low_sodium")

    # whole_grain
    if any(k in name_lower for k in ("whole grain", "whole wheat", "multigrain")):
        tags.append("whole_grain")

    # non_gmo
    if "non-gmo" in name_lower or "non gmo" in name_lower:
        tags.append("non_gmo")

    # dairy_free
    if any(k in name_lower for k in ("dairy free", "dairy-free", "non-dairy")):
        tags.append("dairy_free")

    # nut_free
    if any(k in name_lower for k in ("nut free", "nut-free", "peanut free")):
        tags.append("nut_free")

    # keto
    if "keto" in name_lower:
        tags.append("keto")

    # high_protein — only if bar/shake/powder context
    if "high protein" in name_lower:
        tags.append("high_protein")
    elif "protein" in name_lower and any(w in name_lower for w in ("bar", "shake", "powder")):
        tags.append("high_protein")

    # natural
    if "all natural" in name_lower or "100% natural" in name_lower:
        tags.append("natural")

    # fresh
    if category_lower.startswith("produce"):
        tags.append("fresh")
    elif "fresh" in name_lower and "refreshing" not in name_lower:
        tags.append("fresh")

    return tags


# ---------------------------------------------------------------------------
# 3. Size parsing
# ---------------------------------------------------------------------------
_size_re = re.compile(
    r'(\d+\.?\d*)\s*(fl\s*oz|oz|lbs?|ct|count|pk|pack|gallons?|gal|ml|liters?|litres?|l|kg|grams?|g)\b',
    re.IGNORECASE,
)

_unit_normalize = {
    "fl oz": "fl oz",
    "floz": "fl oz",
    "oz": "oz",
    "lb": "lb",
    "lbs": "lb",
    "ct": "ct",
    "count": "ct",
    "pk": "pk",
    "pack": "pk",
    "gallon": "gal",
    "gallons": "gal",
    "gal": "gal",
    "ml": "ml",
    "l": "L",
    "liter": "L",
    "litre": "L",
    "liters": "L",
    "litres": "L",
    "kg": "kg",
    "g": "g",
    "gram": "g",
    "grams": "g",
}

def _parse_size(name):
    m = _size_re.search(name)
    if not m:
        return None, None
    value = float(m.group(1))
    raw_unit = m.group(2).lower().replace("\t", " ").strip()
    # collapse "fl  oz" to "fl oz"
    raw_unit = re.sub(r'\s+', ' ', raw_unit)
    unit = _unit_normalize.get(raw_unit, raw_unit)
    return value, unit


# ---------------------------------------------------------------------------
# 4. Description generation
# ---------------------------------------------------------------------------
def _make_description(brand, name, category, size_value, size_unit):
    parts = []
    if brand:
        parts.append(brand)
    if name:
        parts.append(name)
    base = " ".join(parts) if parts else "Product"

    if size_value and size_unit:
        # format value: drop .0 for whole numbers
        sv = int(size_value) if size_value == int(size_value) else size_value
        desc = f"{base}, {sv} {size_unit}."
    else:
        desc = f"{base}."

    if category:
        desc += f" Category: {category}."

    return desc


# ---------------------------------------------------------------------------
# Main
# ---------------------------------------------------------------------------
def main():
    t0 = time.time()
    print("Connecting to database...")
    conn = psycopg2.connect(**DB_CONFIG)
    conn.autocommit = False
    cur = conn.cursor()

    # dietary_tags column must exist (created by DBA beforehand)
    print("dietary_tags column assumed present.")

    # Count
    cur.execute("SELECT count(*) FROM canonical_products")
    total = cur.fetchone()[0]
    print(f"Total products to enrich: {total}")

    # Stream through all rows
    cur.execute("""
        SELECT id, name, brand, category, size_value, size_unit
        FROM canonical_products
        ORDER BY id
    """)

    processed = 0
    errors = 0
    batch = []
    snap_true = 0
    snap_false = 0
    tags_set = 0
    sizes_parsed = 0

    while True:
        rows = cur.fetchmany(BATCH_SIZE)
        if not rows:
            break

        updates = []
        for row in rows:
            try:
                pid, name, brand, category, existing_sv, existing_su = row
                name = name or ""
                brand = brand or ""
                category = category or ""
                name_lower = name.lower()
                category_lower = category.lower()

                # 1. SNAP
                is_snap = True
                if _snap_name_pattern.search(name):
                    is_snap = False
                if is_snap and _snap_cat_pattern.search(category):
                    is_snap = False

                if is_snap:
                    snap_true += 1
                else:
                    snap_false += 1

                # 2. Dietary tags
                dtags = _detect_dietary_tags(name_lower, category_lower)
                if dtags:
                    tags_set += 1

                # 3. Size parsing (only if not already populated)
                sv, su = existing_sv, existing_su
                if not sv or not su:
                    parsed_sv, parsed_su = _parse_size(name)
                    if parsed_sv is not None:
                        sv, su = parsed_sv, parsed_su
                        sizes_parsed += 1

                # 4. Description
                desc = _make_description(brand, name, category, sv, su)

                updates.append((is_snap, dtags if dtags else None, sv, su, desc, pid))

            except Exception as e:
                errors += 1
                if errors <= 10:
                    print(f"  ERROR on id={row[0]}: {e}", file=sys.stderr)
                updates.append(None)

        # Batch update
        valid = [u for u in updates if u is not None]
        if valid:
            # Use execute_batch for speed
            update_cur = conn.cursor()
            psycopg2.extras.execute_batch(
                update_cur,
                """
                UPDATE canonical_products
                SET snap_eligible = %s,
                    dietary_tags  = %s,
                    size_value    = COALESCE(%s, size_value),
                    size_unit     = COALESCE(%s, size_unit),
                    description   = %s
                WHERE id = %s
                """,
                valid,
                page_size=BATCH_SIZE,
            )
            update_cur.close()
            conn.commit()

        processed += len(rows)
        if processed % 1000 < BATCH_SIZE:
            elapsed = time.time() - t0
            rate = processed / elapsed if elapsed > 0 else 0
            print(f"  {processed:>6}/{total}  ({rate:.0f} rows/s)  "
                  f"snap={snap_true}Y/{snap_false}N  tags={tags_set}  sizes={sizes_parsed}  errors={errors}")

    elapsed = time.time() - t0
    print(f"\nDone in {elapsed:.1f}s")
    print(f"  Processed:    {processed}")
    print(f"  SNAP true:    {snap_true}")
    print(f"  SNAP false:   {snap_false}")
    print(f"  With tags:    {tags_set}")
    print(f"  Sizes parsed: {sizes_parsed}")
    print(f"  Errors:       {errors}")

    cur.close()
    conn.close()


if __name__ == "__main__":
    main()
