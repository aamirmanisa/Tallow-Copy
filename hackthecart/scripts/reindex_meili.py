#!/usr/bin/env python3
"""Re-index all enriched products from Postgres into Meilisearch."""

import psycopg2
import json
import urllib.request
import time

DB = {
    "dbname": "hackthecart",
    "user": "hackthecart_app",
    "password": "ac57f5b879aeae4c4b29ad4184c19d80",
    "host": "127.0.0.1",
}
MEILI_URL = "http://localhost:7700"
MEILI_KEY = "c299deec78c7b31d3d0db75b5aa25c5c"

STORE_NAMES = {
    "heb": "H-E-B", "kroger": "Kroger", "walmart": "Walmart",
    "target": "Target", "aldi": "Aldi", "sams": "Sam's Club",
    "costco": "Costco", "wholefoods": "Whole Foods", "sprouts": "Sprouts",
    "traderjoes": "Trader Joe's", "fiesta": "Fiesta Mart",
    "hmart": "H Mart", "centralmarket": "Central Market",
}

DEPT_MAP = {
    "meat": "Meat & Seafood", "dairy": "Dairy & Eggs", "produce": "Produce",
    "frozen": "Frozen", "bakery": "Bakery", "deli": "Deli",
    "snacks": "Snacks", "beverages": "Beverages", "pantry": "Pantry",
    "cereal": "Breakfast", "coffee": "Beverages", "condiments": "Condiments & Sauces",
    "international": "International", "organic": "Organic",
    "milk": "Dairy & Eggs", "rice": "Pantry", "pasta": "Pantry",
    "banana": "Produce", "bread": "Bakery", "eggs": "Dairy & Eggs",
    "chicken breast": "Meat & Seafood", "ground beef": "Meat & Seafood",
    "whole milk": "Dairy & Eggs", "oatmeal": "Breakfast",
    "olive oil": "Pantry", "butter": "Dairy & Eggs", "cheese": "Dairy & Eggs",
    "yogurt": "Dairy & Eggs", "juice": "Beverages", "water": "Beverages",
    "chips": "Snacks", "cookies": "Snacks", "candy": "Snacks",
    "soup": "Pantry", "sauce": "Condiments & Sauces",
    "shrimp": "Meat & Seafood", "fish": "Meat & Seafood",
    "chicken": "Meat & Seafood", "pork": "Meat & Seafood", "beef": "Meat & Seafood",
    "turkey": "Meat & Seafood", "sausage": "Meat & Seafood",
    "apple": "Produce", "grape": "Produce", "mango": "Produce",
    "peach": "Produce", "pineapple": "Produce", "cucumber": "Produce",
    "tomato": "Produce", "lettuce": "Produce", "onion": "Produce",
    "potato": "Produce", "pepper": "Produce", "carrot": "Produce",
}


def send_batch(docs):
    data = json.dumps(docs).encode()
    req = urllib.request.Request(
        f"{MEILI_URL}/indexes/products/documents?primaryKey=id",
        data=data,
        headers={
            "Authorization": f"Bearer {MEILI_KEY}",
            "Content-Type": "application/json",
        },
        method="POST",
    )
    resp = urllib.request.urlopen(req)
    return json.loads(resp.read())


def main():
    t0 = time.time()
    print("Connecting to database...")
    conn = psycopg2.connect(**DB)
    cur = conn.cursor()

    # Get all products
    cur.execute("""
        SELECT cp.id, cp.upc, cp.name, cp.brand, cp.category,
               cp.snap_eligible, cp.dietary_tags, cp.image_url,
               cp.description, cp.size_value, cp.size_unit
        FROM canonical_products cp
        ORDER BY cp.id
    """)
    products = cur.fetchall()
    print(f"Fetched {len(products)} products")

    # Get all prices grouped by canonical_id
    cur.execute("""
        SELECT canonical_id, store_id, MIN(price_cents) as price_cents,
               bool_or(on_sale) as on_sale
        FROM price_observation
        GROUP BY canonical_id, store_id
        ORDER BY canonical_id, price_cents
    """)
    prices_raw = cur.fetchall()
    print(f"Fetched {len(prices_raw)} price rows")

    # Index prices by canonical_id
    prices_map = {}
    for cid, sid, pc, onsale in prices_raw:
        if cid not in prices_map:
            prices_map[cid] = []
        prices_map[cid].append({
            "store_id": sid,
            "store_name": STORE_NAMES.get(sid, sid),
            "price_cents": pc,
            "on_sale": onsale or False,
        })

    # Build Meilisearch documents
    batch = []
    total = 0
    batch_count = 0

    for row in products:
        pid, upc, name, brand, cat, snap, dtags, img, desc, sv, su = row
        cid_str = str(pid)
        sb = prices_map.get(cid_str, [])
        sb.sort(key=lambda s: s["price_cents"])

        prices = [s["price_cents"] for s in sb]
        min_p = min(prices) if prices else 0
        max_p = max(prices) if prices else 0
        store_ids = [s["store_id"] for s in sb]

        cat_lower = (cat or "").lower().split(".")[0]
        department = DEPT_MAP.get(cat_lower, cat_lower.title() if cat_lower else "Other")

        doc = {
            "id": pid,
            "equivalence_group_id": f"kr-{upc}" if upc else str(pid),
            "name": name or "",
            "brand": brand or "",
            "category_path": cat or "",
            "department": department,
            "snap_eligible": snap or False,
            "dietary_tags": list(dtags) if dtags else [],
            "image_url": img or "",
            "description": desc or "",
            "min_price_cents": min_p,
            "max_price_cents": max_p,
            "store_breakdown": sb,
            "store_id": store_ids,
            "on_sale": any(s.get("on_sale") for s in sb),
            "on_sale_stores": [s["store_id"] for s in sb if s.get("on_sale")],
            "popularity_score": len(sb) * 10 + (10 if snap else 0),
            "trending_delta_7d": 0.0,
            "last_updated_unix": 1744502400,
        }
        batch.append(doc)
        total += 1

        if len(batch) >= 500:
            resp = send_batch(batch)
            batch_count += 1
            if batch_count % 10 == 0:
                print(f"  Batch {batch_count}: {total} docs sent (taskUid={resp.get('taskUid')})")
            batch = []

    if batch:
        send_batch(batch)
        batch_count += 1

    elapsed = time.time() - t0
    print(f"\nDone in {elapsed:.1f}s")
    print(f"  Total docs sent: {total}")
    print(f"  Batches: {batch_count}")
    print(f"  Products with prices: {len(prices_map)}")
    print(f"  Products without prices: {total - len(prices_map)}")

    cur.close()
    conn.close()


if __name__ == "__main__":
    main()
