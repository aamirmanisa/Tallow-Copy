#!/usr/bin/env python3
"""
Semantic equivalence matching — link ALL similar products across Kroger + HEB.
Uses product name similarity + category + size to find equivalent products.
Aggressive matching: "Kroger Whole Milk 1 gal" = "H-E-B Whole Milk, 1 gal"
"""
import psycopg2
import psycopg2.extras
import re
import time
from collections import defaultdict

DB = {"dbname": "hackthecart", "user": "hackthecart_app", "password": "ac57f5b879aeae4c4b29ad4184c19d80", "host": "127.0.0.1"}

# All brand prefixes to strip for generic matching
BRANDS_TO_STRIP = [
    # Store brands
    "h-e-b", "h‑e‑b", "heb", "kroger", "kroger's",
    "simple truth", "simple truth organic",
    "private selection", "private selection®",
    "hill country fare", "hill country",
    "central market", "central market organics",
    "mi tienda",
    "great value", "market pantry", "good & gather",
    "kirkland signature", "kirkland",
    "member's mark", "sam's choice",
    "365 everyday value", "365 by whole foods",
    "trader joe's", "trader giotto's", "trader ming's",
    "aldi", "specially selected", "fit & active",
    "publix", "winn-dixie", "food lion",
    # Common national brands (strip to match generics)
    "heinz", "kraft", "oscar mayer", "nabisco", "general mills",
    "kellogg's", "post", "quaker", "campbell's",
    "del monte", "dole", "green giant", "birds eye",
    "tyson", "perdue", "foster farms", "pilgrim's",
    "sargento", "tillamook", "cabot", "cracker barrel",
    "land o lakes", "land o' lakes", "challenge",
    "tropicana", "simply", "minute maid", "florida's natural",
    "barilla", "ronzoni", "mueller's", "san giorgio",
    "ragu", "prego", "classico", "bertolli",
    "bounty", "charmin", "cottonelle", "scott",
    "tide", "gain", "all", "arm & hammer",
    "dawn", "palmolive", "cascade", "finish",
]

def strip_brands(name):
    nl = name.lower().strip()
    nl = re.sub(r'[®™©]', '', nl)
    nl = re.sub(r'\s+', ' ', nl)
    for brand in sorted(BRANDS_TO_STRIP, key=len, reverse=True):
        if nl.startswith(brand + " "):
            nl = nl[len(brand):].strip()
            break
        if nl.startswith(brand + "'s "):
            nl = nl[len(brand)+2:].strip()
            break
    return nl.strip()

def extract_size(name):
    """Extract normalized size from product name."""
    nl = name.lower()
    # Match patterns like "1 gal", "16 oz", "12 ct", "64 fl oz"
    m = re.search(r'(\d+\.?\d*)\s*(fl\s*oz|oz|lb|lbs|ct|count|pk|pack|gal|gallon|qt|pt|l|ml|kg|g)\b', nl)
    if m:
        val = float(m.group(1))
        unit = m.group(2).strip().replace("lbs","lb").replace("gallon","gal").replace("count","ct").replace("pack","pk").replace("fl oz","floz")
        unit = re.sub(r'\s+', '', unit)
        return f"{val}{unit}"
    if "gallon" in nl or "gal" in nl:
        if "half" in nl or "1/2" in nl: return "0.5gal"
        return "1gal"
    if "half gallon" in nl: return "0.5gal"
    return ""

def normalize_name(name):
    """Create a matching key from product name."""
    n = strip_brands(name)
    # Remove size info
    n = re.sub(r'\d+\.?\d*\s*(fl\s*oz|oz|lb|lbs|ct|count|pk|pack|gal|gallon|qt|pt|l|ml|kg|g)\b', '', n)
    # Remove common noise words
    n = re.sub(r'\b(original|classic|regular|premium|select|choice|natural|fresh|style|flavored|flavor|homestyle|traditional|old fashioned|extra|ultra|super|mega|big|jumbo|giant|family|value|bonus|special|new|improved)\b', '', n)
    # Remove punctuation
    n = re.sub(r'[,\.\-\(\)\[\]\/\#\&\+]', ' ', n)
    # Collapse whitespace
    n = re.sub(r'\s+', ' ', n).strip()
    # Sort words for order-independent matching
    words = sorted(set(n.split()))
    return ' '.join(words)

def main():
    t0 = time.time()
    conn = psycopg2.connect(**DB)
    cur = conn.cursor()

    # Clean previous equivalence matches
    cur.execute("DELETE FROM price_observation WHERE observation_source = 'equivalence-match'")
    old_deleted = cur.rowcount
    conn.commit()
    print(f"Cleaned {old_deleted} old equivalence links")

    # Load all products
    cur.execute("""
        SELECT cp.id, cp.upc, cp.name, cp.category,
            (SELECT store_id FROM price_observation WHERE canonical_id = cp.id::text LIMIT 1),
            (SELECT price_cents FROM price_observation WHERE canonical_id = cp.id::text ORDER BY price_cents LIMIT 1),
            (SELECT snap_eligible FROM price_observation WHERE canonical_id = cp.id::text LIMIT 1)
        FROM canonical_products cp
        WHERE EXISTS (SELECT 1 FROM price_observation WHERE canonical_id = cp.id::text AND price_cents > 0)
    """)
    products = cur.fetchall()
    print(f"Products with prices: {len(products)}")

    # Separate by store
    kroger_products = []
    heb_products = []
    for pid, upc, name, cat, store, price, snap in products:
        entry = {"id": pid, "upc": upc, "name": name, "cat": cat, "price": price, "snap": snap}
        norm = normalize_name(name)
        size = extract_size(name)
        entry["norm"] = norm
        entry["size"] = size
        entry["key"] = f"{norm}|{size}"

        if store == "heb":
            heb_products.append(entry)
        elif store == "kroger":
            kroger_products.append(entry)

    print(f"Kroger products: {len(kroger_products)}")
    print(f"HEB products: {len(heb_products)}")

    # Build index of HEB products by normalized key
    heb_index = defaultdict(list)
    for h in heb_products:
        heb_index[h["key"]].append(h)

    # Also build a looser index (name only, no size)
    heb_name_index = defaultdict(list)
    for h in heb_products:
        heb_name_index[h["norm"]].append(h)

    # Match Kroger → HEB
    matched = 0
    linked_prices = 0
    match_details = []

    for k in kroger_products:
        # Exact key match (name + size)
        candidates = heb_index.get(k["key"], [])

        # If no exact match, try name-only match
        if not candidates:
            candidates = heb_name_index.get(k["norm"], [])

        if not candidates:
            continue

        # Pick best candidate (same category preferred, then cheapest)
        best = None
        for c in candidates:
            if best is None:
                best = c
            elif c["cat"] == k["cat"] and best["cat"] != k["cat"]:
                best = c
            elif c["price"] and (not best["price"] or c["price"] < best["price"]):
                best = c

        if best and best["price"] and best["price"] > 0:
            # Check not already linked
            cur.execute("SELECT 1 FROM price_observation WHERE canonical_id = %s AND store_id = 'heb'", (str(k["id"]),))
            if not cur.fetchone():
                cur.execute("""
                    INSERT INTO price_observation (canonical_id, store_id, price_cents, on_sale, snap_eligible, observation_source)
                    VALUES (%s, 'heb', %s, false, %s, 'equivalence-match')
                """, (str(k["id"]), best["price"], best["snap"] or False))
                linked_prices += 1

            matched += 1
            if matched <= 30:
                kp = f"${k['price']/100:.2f}" if k['price'] else "?"
                hp = f"${best['price']/100:.2f}" if best['price'] else "?"
                diff = ""
                if k['price'] and best['price']:
                    d = k['price'] - best['price']
                    cheaper = "HEB" if d > 0 else "Kroger"
                    diff = f"${abs(d)/100:.2f} @ {cheaper}"
                match_details.append((k['name'][:40], kp, hp, diff))

    conn.commit()

    print(f"\n=== RESULTS ===")
    print(f"Products matched: {matched}")
    print(f"HEB prices linked: {linked_prices}")

    if match_details:
        print(f"\n{'Kroger Product':<42s} | {'Kroger':>8s} | {'H-E-B':>8s} | {'Savings':>15s}")
        print("-" * 85)
        for name, kp, hp, diff in match_details:
            print(f"{name:<42s} | {kp:>8s} | {hp:>8s} | {diff:>15s}")

    elapsed = time.time() - t0
    print(f"\nDone in {elapsed:.1f}s")

    cur.close()
    conn.close()

if __name__ == "__main__":
    main()
