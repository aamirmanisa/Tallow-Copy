#!/usr/bin/env python3
"""Link Kroger + HEB products by matching UPC/GTIN barcodes.
Merges price observations so one search result shows both store prices."""
import psycopg2
import time

DB = {"dbname": "hackthecart", "user": "hackthecart_app", "password": "ac57f5b879aeae4c4b29ad4184c19d80", "host": "127.0.0.1"}

def main():
    t0 = time.time()
    conn = psycopg2.connect(**DB)
    cur = conn.cursor()

    # Step 1: Load HEB real UPCs from CSV → gtin column
    print("Loading HEB real UPCs from GraphQL data...")
    heb_map = {}
    with open("/tmp/heb_complete.csv") as f:
        f.readline()
        for line in f:
            parts = line.strip().split("|")
            if len(parts) >= 2 and parts[1] and len(parts[1].strip()) >= 6:
                heb_id = parts[0]
                raw_upc = parts[1].strip()
                normalized = raw_upc.lstrip("0").zfill(12)
                heb_map[heb_id] = normalized
    print(f"  {len(heb_map)} HEB UPCs loaded")

    # Update HEB gtin
    for hid, gtin in heb_map.items():
        cur.execute("UPDATE canonical_products SET gtin = %s WHERE upc = %s", (gtin, f"heb-{hid}"))
    conn.commit()
    print("  HEB gtin updated")

    # Step 2: Normalize Kroger UPCs → gtin
    cur.execute("SELECT id, upc FROM canonical_products WHERE upc IS NOT NULL AND upc != '' AND upc NOT LIKE 'heb-%'")
    kroger_rows = cur.fetchall()
    for pid, upc in kroger_rows:
        normalized = upc.lstrip("0").zfill(12)
        cur.execute("UPDATE canonical_products SET gtin = %s WHERE id = %s", (normalized, pid))
    conn.commit()
    print(f"  {len(kroger_rows)} Kroger gtins normalized")

    # Step 3: Find matches
    cur.execute("""
        SELECT h.id, h.name, h.gtin, k.id, k.name
        FROM canonical_products h
        JOIN canonical_products k ON h.gtin = k.gtin AND h.id != k.id
        WHERE h.upc LIKE 'heb-%' AND k.upc NOT LIKE 'heb-%'
        AND h.gtin IS NOT NULL AND LENGTH(h.gtin) >= 8
    """)
    matches = cur.fetchall()
    print(f"\n=== MATCHING PRODUCTS: {len(matches)} ===\n")

    # Step 4: For each match, copy HEB price into Kroger's price_observation
    # so the Kroger product shows prices from both stores
    linked = 0
    for heb_id, heb_name, gtin, kroger_id, kroger_name in matches:
        # Get HEB price
        cur.execute("SELECT price_cents, snap_eligible FROM price_observation WHERE canonical_id = %s AND store_id = 'heb' LIMIT 1", (str(heb_id),))
        heb_price = cur.fetchone()
        if not heb_price:
            continue

        # Add HEB price to Kroger product's price_observation
        cur.execute("""
            INSERT INTO price_observation (canonical_id, store_id, price_cents, on_sale, snap_eligible, observation_source)
            VALUES (%s, 'heb', %s, false, %s, 'gtin-link')
            ON CONFLICT DO NOTHING
        """, (str(kroger_id), heb_price[0], heb_price[1]))
        linked += 1

    conn.commit()
    print(f"  Linked {linked} HEB prices to Kroger products")

    # Show examples
    print("\nSample cross-store products:")
    cur.execute("""
        SELECT cp.name, cp.gtin,
            (SELECT price_cents FROM price_observation WHERE canonical_id = cp.id::text AND store_id = 'kroger' LIMIT 1),
            (SELECT price_cents FROM price_observation WHERE canonical_id = cp.id::text AND store_id = 'heb' LIMIT 1)
        FROM canonical_products cp
        WHERE cp.upc NOT LIKE 'heb-%'
        AND EXISTS (SELECT 1 FROM price_observation WHERE canonical_id = cp.id::text AND store_id = 'heb')
        AND EXISTS (SELECT 1 FROM price_observation WHERE canonical_id = cp.id::text AND store_id = 'kroger')
        LIMIT 15
    """)
    print(f"{'Product':<45s} | {'Kroger':>8s} | {'H-E-B':>8s} | {'Save':>6s}")
    print("-" * 80)
    for name, gtin, kp, hp in cur.fetchall():
        if kp and hp:
            save = kp - hp
            cheaper = "HEB" if hp < kp else "Kroger"
            print(f"{name[:45]:<45s} | ${kp/100:>6.2f} | ${hp/100:>6.2f} | ${abs(save)/100:>5.2f} {cheaper}")

    elapsed = time.time() - t0
    print(f"\nDone in {elapsed:.1f}s")

    # Verify total
    cur.execute("SELECT COUNT(DISTINCT canonical_id) FROM price_observation WHERE store_id = 'heb' AND observation_source = 'gtin-link'")
    print(f"Products with both Kroger + HEB prices: {cur.fetchone()[0]}")

    cur.close()
    conn.close()

if __name__ == "__main__":
    main()
