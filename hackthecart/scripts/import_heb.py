#!/usr/bin/env python3
"""Import H-E-B scraped products into canonical_products + price_observation."""

import psycopg2
import psycopg2.extras
import re
import time

DB = {
    "dbname": "hackthecart",
    "user": "hackthecart_app",
    "password": "ac57f5b879aeae4c4b29ad4184c19d80",
    "host": "127.0.0.1",
}

def parse_price_cents(price_str):
    try:
        return int(float(price_str) * 100) if price_str.strip() else 0
    except:
        return 0

def extract_product_id(url):
    # https://www.heb.com/product-detail/h-e-b-whole-milk-1-gal/314130 -> 314130
    m = re.search(r'/(\d+)$', url)
    return m.group(1) if m else None

def detect_category(name, dept):
    nl = name.lower()
    if any(w in nl for w in ['milk', 'cream', 'yogurt', 'cheese', 'butter', 'egg']): return 'dairy'
    if any(w in nl for w in ['chicken', 'beef', 'pork', 'turkey', 'steak', 'bacon', 'sausage', 'meat', 'salmon', 'shrimp', 'fish']): return 'meat'
    if any(w in nl for w in ['banana', 'apple', 'orange', 'grape', 'berry', 'avocado', 'tomato', 'potato', 'onion', 'lettuce', 'broccoli', 'carrot', 'pepper', 'garlic', 'corn', 'spinach', 'celery', 'mushroom', 'fruit', 'vegetable']): return 'produce'
    if any(w in nl for w in ['bread', 'bagel', 'bun', 'roll', 'tortilla', 'muffin', 'cake', 'pie', 'cookie', 'brownie']): return 'bakery'
    if any(w in nl for w in ['frozen', 'ice cream', 'popsicle']): return 'frozen'
    if any(w in nl for w in ['chip', 'cracker', 'pretzel', 'popcorn', 'candy', 'chocolate', 'gummy', 'snack']): return 'snacks'
    if any(w in nl for w in ['soda', 'juice', 'water', 'coffee', 'tea', 'energy drink', 'kombucha', 'lemonade']): return 'beverages'
    if any(w in nl for w in ['cereal', 'oatmeal', 'granola', 'pancake', 'waffle', 'syrup']): return 'cereal'
    if any(w in nl for w in ['sauce', 'ketchup', 'mustard', 'mayo', 'dressing', 'vinegar', 'hot sauce', 'salsa']): return 'condiments'
    if any(w in nl for w in ['rice', 'pasta', 'bean', 'soup', 'broth', 'flour', 'sugar', 'oil', 'honey', 'spice', 'salt', 'pepper', 'canned']): return 'pantry'
    if any(w in nl for w in ['beer', 'wine', 'vodka', 'tequila', 'whiskey', 'bourbon', 'seltzer', 'cider']): return 'beverages'
    if any(w in nl for w in ['dog food', 'cat food', 'pet', 'kitty', 'puppy']): return 'pet'
    if any(w in nl for w in ['diaper', 'baby food', 'formula', 'wipes']): return 'baby'
    if any(w in nl for w in ['paper towel', 'toilet paper', 'trash bag', 'detergent', 'bleach', 'cleaner', 'soap']): return 'household'
    if any(w in nl for w in ['shampoo', 'toothpaste', 'deodorant', 'lotion', 'vitamin', 'medicine']): return 'health'
    return dept if dept else 'other'

def detect_dietary_tags(name):
    nl = name.lower()
    tags = []
    if 'organic' in nl: tags.append('organic')
    if 'gluten free' in nl or 'gluten-free' in nl: tags.append('gluten_free')
    if 'vegan' in nl or 'plant based' in nl or 'plant-based' in nl: tags.append('vegan')
    if 'sugar free' in nl or 'sugar-free' in nl or 'zero sugar' in nl: tags.append('sugar_free')
    if 'low sodium' in nl or 'reduced sodium' in nl: tags.append('low_sodium')
    if 'whole grain' in nl or 'whole wheat' in nl: tags.append('whole_grain')
    if 'keto' in nl: tags.append('keto')
    if 'kosher' in nl: tags.append('kosher')
    if 'non-gmo' in nl or 'non gmo' in nl: tags.append('non_gmo')
    if 'dairy free' in nl or 'dairy-free' in nl or 'lactose free' in nl: tags.append('dairy_free')
    if 'high protein' in nl: tags.append('high_protein')
    return tags

def main():
    t0 = time.time()
    print("Reading HEB products...")

    with open("/tmp/heb_products.csv", "r", encoding="utf-8") as f:
        lines = f.readlines()

    header = lines[0].strip()
    print(f"Header: {header}")
    data = lines[1:]
    print(f"Products: {len(data)}")

    conn = psycopg2.connect(**DB)
    cur = conn.cursor()

    inserted = 0
    prices_added = 0
    skipped = 0

    for line in data:
        parts = line.strip().split("|")
        if len(parts) < 6:
            skipped += 1
            continue

        name = parts[0].strip()
        price_str = parts[1].strip()
        size = parts[2].strip()
        image = parts[3].strip()
        url = parts[4].strip()
        snap = parts[5].strip() == '1'
        dept = parts[6].strip() if len(parts) > 6 else ''

        if not name or not url:
            skipped += 1
            continue

        product_id = extract_product_id(url)
        if not product_id:
            skipped += 1
            continue

        price_cents = parse_price_cents(price_str)
        category = detect_category(name, dept)
        tags = detect_dietary_tags(name)

        # Extract brand from name (H-E-B, Central Market, Hill Country Fare, etc.)
        brand = ''
        if name.startswith('H-E-B '): brand = 'H-E-B'
        elif name.startswith('Central Market '): brand = 'Central Market'
        elif name.startswith('Hill Country Fare '): brand = 'Hill Country Fare'
        elif name.startswith('Mi Tienda '): brand = 'Mi Tienda'
        else:
            # Try to extract brand from first word(s) before product type
            words = name.split()
            if len(words) >= 2 and words[0][0].isupper():
                # Check for known brand patterns
                for i in range(min(4, len(words)), 0, -1):
                    candidate = ' '.join(words[:i])
                    if candidate.endswith(('®', '™')):
                        brand = candidate.rstrip('®™').strip()
                        break

        # Size parsing
        size_value = None
        size_unit = None
        sm = re.search(r'(\d+\.?\d*)\s*(oz|fl oz|lb|ct|gal|ml|pk|count|each|ea)', size, re.I)
        if sm:
            size_value = float(sm.group(1))
            size_unit = sm.group(2).lower()

        description = f"{brand + ' ' if brand else ''}{name}. Category: {category}."

        # Check if product already exists by HEB product ID
        upc = f"heb-{product_id}"
        cur.execute("SELECT id FROM canonical_products WHERE upc = %s", (upc,))
        existing = cur.fetchone()

        if existing:
            canonical_id = str(existing[0])
            # Update existing
            cur.execute("""
                UPDATE canonical_products SET
                    name = %s, brand = COALESCE(NULLIF(%s, ''), brand),
                    image_url = COALESCE(NULLIF(%s, ''), image_url),
                    snap_eligible = %s, dietary_tags = %s,
                    description = %s, category = %s,
                    size_value = COALESCE(%s, size_value),
                    size_unit = COALESCE(%s, size_unit)
                WHERE id = %s
            """, (name, brand, image if image else None, snap, tags if tags else None, description, category, size_value, size_unit, existing[0]))
        else:
            cur.execute("""
                INSERT INTO canonical_products (upc, name, brand, category, image_url, snap_eligible, dietary_tags, description, size_value, size_unit)
                VALUES (%s, %s, %s, %s, %s, %s, %s, %s, %s, %s)
                RETURNING id
            """, (upc, name, brand, category, image if image else None, snap, tags if tags else None, description, size_value, size_unit))
            result = cur.fetchone()
            canonical_id = str(result[0])
            inserted += 1

            # Add price observation
            if price_cents > 0:
                cur.execute("""
                    INSERT INTO price_observation (canonical_id, store_id, price_cents, on_sale, snap_eligible, observation_source)
                    VALUES (%s, 'heb', %s, false, %s, 'heb-scrape-tor')
                    ON CONFLICT DO NOTHING
                """, (canonical_id, price_cents, snap))
                prices_added += 1

        if inserted % 1000 == 0 and inserted > 0:
            conn.commit()
            print(f"  {inserted} products, {prices_added} prices...")

    conn.commit()

    # Delete old HEB seed prices
    cur.execute("DELETE FROM price_observation WHERE store_id = 'heb' AND observation_source = 'seed'")
    old_deleted = cur.rowcount
    conn.commit()

    elapsed = time.time() - t0
    print(f"\nDone in {elapsed:.1f}s")
    print(f"  Products inserted/updated: {inserted}")
    print(f"  Prices added: {prices_added}")
    print(f"  Old seed prices deleted: {old_deleted}")
    print(f"  Skipped: {skipped}")

    # Verify
    cur.execute("SELECT COUNT(*) FROM price_observation WHERE store_id = 'heb'")
    print(f"  Total HEB prices in DB: {cur.fetchone()[0]}")
    cur.execute("SELECT COUNT(*) FROM canonical_products WHERE upc LIKE 'heb-%'")
    print(f"  Total HEB products in DB: {cur.fetchone()[0]}")

    cur.close()
    conn.close()

if __name__ == "__main__":
    main()
