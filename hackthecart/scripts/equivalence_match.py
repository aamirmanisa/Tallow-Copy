#!/usr/bin/env python3
"""
Equivalence matching — link products across stores by generic product type.
"H-E-B Whole Milk 1 gal" = "Kroger Vitamin D Whole Milk Gallon" = same product.

Strategy:
1. Strip brand names from product names
2. Normalize sizes (1 gal = gallon = 128 oz)
3. Extract generic product type ("whole milk", "large eggs", "chicken breast")
4. Match products with same generic type + similar size
5. Link them via equivalence_group so they show multi-store prices
"""
import psycopg2
import psycopg2.extras
import re
import time
from collections import defaultdict

DB = {"dbname": "hackthecart", "user": "hackthecart_app", "password": "ac57f5b879aeae4c4b29ad4184c19d80", "host": "127.0.0.1"}

# Brands to strip from names for generic matching
BRANDS = [
    "h-e-b", "heb", "kroger", "simple truth", "private selection",
    "great value", "hill country fare", "central market", "mi tienda",
    "kirkland", "market pantry", "good gather", "archer farms",
    "store brand", "generic", "our family",
    # National brands (keep for matching — same brand at both stores)
]

# Size normalization
SIZE_NORMALIZE = {
    "gallon": "gal", "gallons": "gal", "gal": "gal",
    "half gallon": "0.5gal", "1/2 gal": "0.5gal", "1/2 gallon": "0.5gal",
    "quart": "qt", "qt": "qt",
    "pint": "pt", "pt": "pt",
    "liter": "l", "litre": "l", "l": "l",
    "lb": "lb", "lbs": "lb", "pound": "lb", "pounds": "lb",
    "oz": "oz", "ounce": "oz", "ounces": "oz",
    "fl oz": "floz", "fluid ounce": "floz",
    "ct": "ct", "count": "ct", "pk": "pk", "pack": "pk",
    "each": "ea", "ea": "ea",
}


def strip_brand(name):
    """Remove brand names from product name to get generic description."""
    nl = name.lower().strip()
    # Remove registered/trademark symbols
    nl = re.sub(r'[®™©]', '', nl)
    # Strip known brands
    for brand in BRANDS:
        if nl.startswith(brand + " "):
            nl = nl[len(brand):].strip()
        elif nl.startswith(brand + "'s "):
            nl = nl[len(brand) + 2:].strip()
    # Remove leading articles
    nl = re.sub(r'^(the|a|an) ', '', nl)
    return nl.strip()


def normalize_size(text):
    """Extract and normalize size from product name/size field."""
    if not text:
        return ""
    t = text.lower()
    # Common patterns
    m = re.search(r'(\d+\.?\d*)\s*(fl\s*oz|oz|lb|lbs|ct|count|pk|pack|gal|gallon|qt|pt|l|ml|each|ea)', t)
    if m:
        val = float(m.group(1))
        unit = m.group(2).strip()
        for k, v in SIZE_NORMALIZE.items():
            if unit == k or unit.startswith(k):
                unit = v
                break
        return f"{val}{unit}"
    # "1 gallon", "half gallon"
    if "gallon" in t or "gal" in t:
        if "half" in t or "1/2" in t:
            return "0.5gal"
        return "1gal"
    return ""


def extract_generic_type(name):
    """Extract the generic product type from a stripped name."""
    nl = name.lower()
    # Remove size info
    nl = re.sub(r'\d+\.?\d*\s*(fl\s*oz|oz|lb|lbs|ct|count|pk|pack|gal|gallon|qt|pt|l|ml|each|ea)\b', '', nl)
    # Remove common filler words
    nl = re.sub(r'\b(style|flavor|flavored|original|classic|regular|premium|select|choice|natural|fresh|organic|free range|cage free|pasture raised)\b', '', nl)
    # Collapse whitespace
    nl = re.sub(r'\s+', ' ', nl).strip()
    # Remove trailing punctuation and size descriptors
    nl = re.sub(r'[,\-]+$', '', nl).strip()
    return nl


def main():
    t0 = time.time()
    conn = psycopg2.connect(**DB)
    cur = conn.cursor()

    # Get all products with prices
    cur.execute("""
        SELECT cp.id, cp.upc, cp.name, cp.category, cp.size_value, cp.size_unit,
            (SELECT store_id FROM price_observation WHERE canonical_id = cp.id::text LIMIT 1) as store
        FROM canonical_products cp
        WHERE EXISTS (SELECT 1 FROM price_observation WHERE canonical_id = cp.id::text AND price_cents > 0)
        ORDER BY cp.id
    """)
    products = cur.fetchall()
    print(f"Products with prices: {len(products)}")

    # Build generic product keys
    product_groups = defaultdict(list)  # generic_key -> [(id, store, name)]

    for pid, upc, name, category, size_val, size_unit, store in products:
        generic = strip_brand(name)
        generic_type = extract_generic_type(generic)
        size = normalize_size(f"{size_val or ''} {size_unit or ''}")
        if not size:
            size = normalize_size(name)

        # Key = generic type + size + category
        cat_simple = (category or "").lower().split("/")[0].split("&")[0].strip()
        key = f"{generic_type}|{size}|{cat_simple}"

        product_groups[key].append((pid, store, name, upc))

    # Find groups with products from multiple stores
    multi_store_groups = {}
    for key, items in product_groups.items():
        stores = set(s for _, s, _, _ in items)
        if len(stores) >= 2 and len(key.split("|")[0]) >= 5:
            multi_store_groups[key] = items

    print(f"Product groups with 2+ stores: {len(multi_store_groups)}")

    # Link them: for each multi-store group, pick the Kroger product as primary
    # and add HEB prices to it
    linked = 0
    for key, items in multi_store_groups.items():
        kroger_items = [(pid, name, upc) for pid, store, name, upc in items if store == "kroger"]
        heb_items = [(pid, name, upc) for pid, store, name, upc in items if store == "heb"]

        if not kroger_items or not heb_items:
            continue

        # Use first Kroger product as primary
        primary_id = kroger_items[0][0]

        # Get HEB price
        for heb_pid, heb_name, heb_upc in heb_items:
            cur.execute("SELECT price_cents, snap_eligible FROM price_observation WHERE canonical_id = %s AND store_id = 'heb' LIMIT 1", (str(heb_pid),))
            heb_price = cur.fetchone()
            if heb_price and heb_price[0] > 0:
                # Check if already linked
                cur.execute("SELECT 1 FROM price_observation WHERE canonical_id = %s AND store_id = 'heb'", (str(primary_id),))
                if not cur.fetchone():
                    cur.execute("""
                        INSERT INTO price_observation (canonical_id, store_id, price_cents, on_sale, snap_eligible, observation_source)
                        VALUES (%s, 'heb', %s, false, %s, 'equivalence-match')
                    """, (str(primary_id), heb_price[0], heb_price[1] or False))
                    linked += 1
                break  # Only link one HEB price per group

    conn.commit()
    print(f"Linked {linked} HEB prices to Kroger products via equivalence matching")

    # Show examples
    cur.execute("""
        SELECT cp.name,
            (SELECT price_cents FROM price_observation WHERE canonical_id = cp.id::text AND store_id = 'kroger' LIMIT 1) as kp,
            (SELECT price_cents FROM price_observation WHERE canonical_id = cp.id::text AND store_id = 'heb' AND observation_source = 'equivalence-match' LIMIT 1) as hp
        FROM canonical_products cp
        WHERE EXISTS (SELECT 1 FROM price_observation WHERE canonical_id = cp.id::text AND store_id = 'heb' AND observation_source = 'equivalence-match')
        ORDER BY cp.name
        LIMIT 20
    """)
    rows = cur.fetchall()
    if rows:
        print(f"\n{'Product':<50s} | {'Kroger':>8s} | {'H-E-B':>8s} | {'Save':>8s}")
        print("-" * 85)
        for name, kp, hp in rows:
            if kp and hp:
                diff = kp - hp
                cheaper = "@ HEB" if hp < kp else "@ Kroger"
                print(f"{name[:50]:<50s} | ${kp/100:>6.2f} | ${hp/100:>6.2f} | ${abs(diff)/100:>6.2f} {cheaper}")

    elapsed = time.time() - t0
    print(f"\nDone in {elapsed:.1f}s")

    # Summary
    cur.execute("SELECT COUNT(DISTINCT canonical_id) FROM price_observation WHERE observation_source = 'equivalence-match'")
    print(f"Total products with cross-store prices: {cur.fetchone()[0]}")

    cur.close()
    conn.close()

if __name__ == "__main__":
    main()
