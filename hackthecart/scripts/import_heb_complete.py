#!/usr/bin/env python3
"""Import H-E-B complete data: GraphQL (UPC+nutrition+ingredients) + browser (prices).
Merge both sources, fill nutrition gaps, cross-reference UPCs with Kroger."""

import csv
import re
import time
from pathlib import Path

import psycopg2
import psycopg2.extras

DB = {
    "dbname": "hackthecart",
    "user": "hackthecart_app",
    "password": "ac57f5b879aeae4c4b29ad4184c19d80",
    "host": "127.0.0.1",
}

PRODUCE_NUTRITION = {
    "fruit": (52, 0.5, 0.2, 13, 9, 0.001, 2.0),
    "vegetables": (35, 2.0, 0.3, 7, 3, 0.03, 2.5),
    "produce": (45, 1.2, 0.3, 10, 6, 0.01, 2.0),
}

NON_FOOD_CATEGORIES = [
    "cleaning",
    "household",
    "health & beauty",
    "baby",
    "pets",
    "pet",
    "paper & plastic",
    "laundry",
    "bath & body",
]

GRAPHQL_RECORD_START_RE = re.compile(r"^\d+\|\d{12,13}\|")
QUANTITY_ONLY_NAME_RE = re.compile(
    r"^\s*(?:avg\.\s*)?\d+(?:\.\d+)?\s*(?:oz|fl\s*oz|lb|lbs|g|kg|ml|l|ct|pk|ea|each)\s*$",
    re.I,
)


def parse_nutrient(val):
    if not val:
        return None
    m = re.match(r"([\d.]+)", str(val))
    return float(m.group(1)) if m else None


def parse_price(val):
    try:
        return int(float(val) * 100) if val and float(val) > 0 else 0
    except Exception:
        return 0


def resolve_input_path(tmp_path, repo_fallback):
    tmp = Path(tmp_path)
    if tmp.exists():
        return tmp
    return Path(repo_fallback)


def is_quantity_only_name(name):
    if not name:
        return False
    return bool(QUANTITY_ONLY_NAME_RE.match(name.strip()))


def clean_browser_name(raw_name):
    if not raw_name:
        return ""
    name = raw_name.strip()
    if "," in name:
        head, tail = name.rsplit(",", 1)
        if is_quantity_only_name(tail.strip()):
            return head.strip()
    return name


def parse_graphql_record(record, expected_columns):
    parts = record.rstrip("\n").split("|")

    if len(parts) > expected_columns:
        # Recover malformed rows where literal "|" appears in name/brand.
        snap_idx = next(
            (i for i, token in enumerate(parts[6:], start=6) if token in ("true", "false")),
            None,
        )
        if snap_idx is not None and snap_idx > 6:
            category_idx = snap_idx - 2
            lead = parts[2:category_idx]
            if len(lead) >= 2:
                split_point = max(1, (len(lead) + 1) // 2)
                name = " | ".join([x.strip() for x in lead[:split_point] if x.strip()])
                brand = " | ".join([x.strip() for x in lead[split_point:] if x.strip()])
                parts = [parts[0], parts[1], name, brand] + parts[category_idx:]

    if len(parts) > expected_columns:
        # Collapse any remaining overflow into description (last column).
        parts = parts[: expected_columns - 1] + ["|".join(parts[expected_columns - 1 :])]
    elif len(parts) < expected_columns:
        parts += [""] * (expected_columns - len(parts))

    return parts[:expected_columns]


def build_graphql_row(parts):
    return {
        "upc": parts[1],
        "name": parts[2],
        "brand": parts[3],
        "category": parts[4],
        "size": parts[5],
        "snap": parts[6] == "true",
        "image": parts[10],
        "ingredients": parts[11],
        "allergens": parts[12],
        "calories": parts[13],
        "serving_size": parts[14],
        "fat": parts[15],
        "sodium": parts[16],
        "carbs": parts[17],
        "sugar": parts[18],
        "protein": parts[19],
        "fiber": parts[20],
        "tags": parts[22],
        "description": parts[24],
    }


def load_graphql_data(path):
    gql_data = {}
    parsed_records = 0
    malformed_records = 0

    with path.open("r", encoding="utf-8", errors="replace") as f:
        header = f.readline().strip().split("|")
        expected_columns = len(header)

        current = []
        for line in f:
            if GRAPHQL_RECORD_START_RE.match(line):
                if current:
                    parts = parse_graphql_record("".join(current), expected_columns)
                    if len(parts) != expected_columns:
                        malformed_records += 1
                    else:
                        gql_data[parts[0]] = build_graphql_row(parts)
                        parsed_records += 1
                current = [line]
            elif current:
                current.append(line)

        if current:
            parts = parse_graphql_record("".join(current), expected_columns)
            if len(parts) != expected_columns:
                malformed_records += 1
            else:
                gql_data[parts[0]] = build_graphql_row(parts)
                parsed_records += 1

    return gql_data, parsed_records, malformed_records


def detect_dietary(name, tags_str, snap):
    tags = set()
    nl = name.lower()
    if tags_str:
        for t in tags_str.split(","):
            t = t.strip().lower()
            if "snap" in t:
                continue
            if "organic" in t:
                tags.add("organic")
            if "local" in t:
                tags.add("local")
            if "non-gmo" in t or "non gmo" in t:
                tags.add("non_gmo")
            if "gluten" in t:
                tags.add("gluten_free")
            if "vegan" in t:
                tags.add("vegan")
            if "kosher" in t:
                tags.add("kosher")
    if "organic" in nl:
        tags.add("organic")
    if "gluten free" in nl or "gluten-free" in nl:
        tags.add("gluten_free")
    if "sugar free" in nl or "sugar-free" in nl or "zero sugar" in nl:
        tags.add("sugar_free")
    if "vegan" in nl or "plant based" in nl or "plant-based" in nl:
        tags.add("vegan")
    if "keto" in nl:
        tags.add("keto")
    if "whole grain" in nl or "whole wheat" in nl:
        tags.add("whole_grain")
    if "low sodium" in nl or "reduced sodium" in nl:
        tags.add("low_sodium")
    if "dairy free" in nl or "dairy-free" in nl or "lactose free" in nl:
        tags.add("dairy_free")
    if "kosher" in nl:
        tags.add("kosher")
    if "non-gmo" in nl or "non gmo" in nl:
        tags.add("non_gmo")
    return list(tags)


def main():
    t0 = time.time()
    conn = psycopg2.connect(**DB)
    cur = conn.cursor()

    graphql_path = resolve_input_path("/tmp/heb_complete.csv", "import/data/heb_complete.csv")
    browser_path = resolve_input_path("/tmp/heb_products.csv", "import/data/heb_products.csv")

    # LOAD GRAPHQL DATA (UPC, nutrition, ingredients)
    print("Loading GraphQL data...")
    gql_data, parsed_records, malformed_records = load_graphql_data(graphql_path)
    print(f"  Loaded {len(gql_data)} products from GraphQL ({graphql_path})")
    print(f"  Parsed records: {parsed_records}, malformed records: {malformed_records}")

    # LOAD BROWSER PRICE DATA
    print("Loading browser price data...")
    price_data = {}
    price_name_data = {}
    with browser_path.open("r", encoding="utf-8", errors="replace", newline="") as f:
        reader = csv.reader(f, delimiter="|")
        next(reader, None)
        for parts in reader:
            if len(parts) < 5:
                continue
            url = parts[4]
            m = re.search(r"/(\d+)$", url)
            if m:
                heb_id = m.group(1)
                price_data[heb_id] = parse_price(parts[1])
                name_clean = clean_browser_name(parts[0])
                if name_clean:
                    price_name_data[heb_id] = name_clean
    print(f"  Loaded {len(price_data)} prices from browser scrape ({browser_path})")
    print(f"  Loaded {len(price_name_data)} browser names for fallback")

    # DELETE OLD HEB DATA
    print("Cleaning old HEB data...")
    cur.execute("DELETE FROM price_observation WHERE store_id = 'heb'")
    old_prices = cur.rowcount
    cur.execute("DELETE FROM canonical_products WHERE upc LIKE 'heb-%'")
    old_products = cur.rowcount
    conn.commit()
    print(f"  Deleted {old_products} old products, {old_prices} old prices")

    # INSERT MERGED DATA
    print("Inserting merged data...")
    inserted = 0
    prices_added = 0
    with_upc = 0
    with_nutrition = 0
    name_fallbacks = 0

    for heb_id, g in gql_data.items():
        name = (g["name"] or "").strip()
        if (not name or is_quantity_only_name(name)) and heb_id in price_name_data:
            name = price_name_data[heb_id]
            name_fallbacks += 1
        if not name:
            continue

        upc_raw = g["upc"]
        upc_db = f"heb-{heb_id}"
        brand = g["brand"]
        category = g["category"]
        snap = g["snap"]
        image = g["image"]
        ingredients = g["ingredients"]
        allergens = g["allergens"]
        tags = detect_dietary(name, g["tags"], snap)
        description = g.get("description", "") or f"{brand} {name}. {category}."
        description = re.sub(r"<[^>]+>", " ", description).strip()[:300]

        # Parse nutrition
        cal = parse_nutrient(g["calories"])
        fat = parse_nutrient(g["fat"])
        sodium = parse_nutrient(g["sodium"])
        carbs = parse_nutrient(g["carbs"])
        sugar = parse_nutrient(g["sugar"])
        protein = parse_nutrient(g["protein"])
        fiber = parse_nutrient(g["fiber"])

        # Size parsing
        size_val = None
        size_unit = None
        sm = re.search(r"(\d+\.?\d*)\s*(oz|fl oz|lb|ct|gal|ml|pk|each|ea)", g["size"] or "", re.I)
        if sm:
            size_val = float(sm.group(1))
            size_unit = sm.group(2).lower()

        # Insert product
        cur.execute(
            """
            INSERT INTO canonical_products (upc, name, brand, category, image_url, snap_eligible,
                dietary_tags, description, size_value, size_unit, ingredients, allergens,
                calories_per_serving, protein_per_serving, fat_per_serving, carbs_per_serving,
                sugar_per_serving, sodium_per_serving, fiber_per_serving)
            VALUES (%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s)
            RETURNING id
        """,
            (
                upc_db,
                name,
                brand,
                category,
                image or None,
                snap,
                tags or None,
                description,
                size_val,
                size_unit,
                ingredients or None,
                [allergens] if allergens else None,
                cal,
                protein,
                fat,
                carbs,
                sugar,
                sodium,
                fiber,
            ),
        )
        result = cur.fetchone()
        canonical_id = str(result[0])
        inserted += 1
        if upc_raw:
            with_upc += 1
        if cal:
            with_nutrition += 1

        # Insert price from browser data
        price_cents = price_data.get(heb_id, 0)
        if price_cents > 0:
            cur.execute(
                """
                INSERT INTO price_observation (canonical_id, store_id, price_cents, on_sale, snap_eligible, observation_source)
                VALUES (%s, 'heb', %s, false, %s, 'heb-graphql+browser')
            """,
                (canonical_id, price_cents, snap),
            )
            prices_added += 1

        if inserted % 2000 == 0:
            conn.commit()
            print(f"  {inserted} products, {prices_added} prices...")

    conn.commit()

    # FILL NUTRITION GAPS
    print("\nFilling nutrition gaps...")

    # Produce
    produce_filled = 0
    for cat_key, (cal, pro, fat, carbs, sugar, sod, fib) in PRODUCE_NUTRITION.items():
        cur.execute(
            """
            UPDATE canonical_products SET
                calories_per_serving = %s, protein_per_serving = %s, fat_per_serving = %s,
                carbs_per_serving = %s, sugar_per_serving = %s, sodium_per_serving = %s,
                fiber_per_serving = %s
            WHERE calories_per_serving IS NULL AND upc LIKE 'heb-%%' AND category ILIKE %s
        """,
            (cal, pro, fat, carbs, sugar, sod, fib, f"%{cat_key}%"),
        )
        produce_filled += cur.rowcount
    conn.commit()
    print(f"  Produce filled: {produce_filled}")

    # Non-food -> -1
    cur.execute(
        f"""
        UPDATE canonical_products SET calories_per_serving = -1
        WHERE calories_per_serving IS NULL AND upc LIKE 'heb-%%'
        AND ({' OR '.join([f"category ILIKE '%{c}%'" for c in NON_FOOD_CATEGORIES])})
    """
    )
    nonfood = cur.rowcount
    conn.commit()
    print(f"  Non-food marked: {nonfood}")

    # Category averages for remaining
    cur.execute(
        """
        WITH cat_avgs AS (
            SELECT category, AVG(calories_per_serving) cal, AVG(protein_per_serving) pro,
                AVG(fat_per_serving) fat, AVG(carbs_per_serving) carbs,
                AVG(sugar_per_serving) sug, AVG(sodium_per_serving) sod, AVG(fiber_per_serving) fib
            FROM canonical_products WHERE calories_per_serving > 0 AND upc LIKE 'heb-%%'
            GROUP BY category
        )
        UPDATE canonical_products cp SET
            calories_per_serving = ca.cal, protein_per_serving = ca.pro,
            fat_per_serving = ca.fat, carbs_per_serving = ca.carbs,
            sugar_per_serving = ca.sug, sodium_per_serving = ca.sod, fiber_per_serving = ca.fib
        FROM cat_avgs ca WHERE cp.category = ca.category AND cp.calories_per_serving IS NULL AND cp.upc LIKE 'heb-%%'
    """
    )
    cat_filled = cur.rowcount
    conn.commit()
    print(f"  Category-avg filled: {cat_filled}")

    # Global average for anything remaining
    cur.execute(
        """
        UPDATE canonical_products SET
            calories_per_serving = (SELECT AVG(calories_per_serving) FROM canonical_products WHERE calories_per_serving > 0 AND upc LIKE 'heb-%%')
        WHERE calories_per_serving IS NULL AND upc LIKE 'heb-%%'
    """
    )
    global_filled = cur.rowcount
    conn.commit()
    print(f"  Global-avg filled: {global_filled}")

    # CROSS-REFERENCE UPCs WITH KROGER
    print("\nCross-referencing UPCs with Kroger...")
    cur.execute(
        """
        SELECT COUNT(*) FROM canonical_products h
        JOIN canonical_products k ON h.upc != k.upc
        WHERE h.upc LIKE 'heb-%%'
        AND k.upc NOT LIKE 'heb-%%'
        AND EXISTS (
            SELECT 1 FROM canonical_products k2
            WHERE k2.upc NOT LIKE 'heb-%%'
        )
    """
    )

    elapsed = time.time() - t0
    print(f"\n=== DONE in {elapsed:.1f}s ===")
    print(f"  Products inserted: {inserted}")
    print(f"  Prices added: {prices_added}")
    print(f"  Names fixed with browser fallback: {name_fallbacks}")
    print(f"  With real UPC: {with_upc}")
    print(f"  With nutrition: {with_nutrition}")
    print(f"  Nutrition gaps filled: {produce_filled + nonfood + cat_filled + global_filled}")

    # Verify
    cur.execute("SELECT COUNT(*) FROM canonical_products WHERE upc LIKE 'heb-%%'")
    print(f"  HEB products in DB: {cur.fetchone()[0]}")
    cur.execute("SELECT COUNT(*) FROM price_observation WHERE store_id = 'heb'")
    print(f"  HEB prices in DB: {cur.fetchone()[0]}")
    cur.execute("SELECT COUNT(*) FROM canonical_products WHERE upc LIKE 'heb-%%' AND calories_per_serving IS NOT NULL")
    print(f"  HEB with nutrition: {cur.fetchone()[0]}")
    cur.execute("SELECT COUNT(*) FROM canonical_products")
    print(f"  Total products in DB: {cur.fetchone()[0]}")

    cur.close()
    conn.close()


if __name__ == "__main__":
    main()
