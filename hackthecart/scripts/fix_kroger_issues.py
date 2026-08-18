#!/usr/bin/env python3
"""Fix Kroger data issues found in audit."""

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


def main():
    t0 = time.time()
    conn = psycopg2.connect(**DB)
    conn.autocommit = False
    cur = conn.cursor()

    # ═══ FIX 1: Bad image URLs (14 rows with prices/sizes as URLs) ═══
    print("Fix 1: Bad image URLs...")
    cur.execute("""
        UPDATE canonical_products
        SET image_url = NULL
        WHERE image_url IS NOT NULL
          AND image_url != ''
          AND image_url NOT LIKE 'http%'
    """)
    bad_img = cur.rowcount
    conn.commit()
    print(f"  Cleared {bad_img} bad image URLs")

    # ═══ FIX 2: SNAP false-negatives — "vitamin" matching Vitamin D Milk ═══
    # The issue: "vitamin" keyword catches "Vitamin D Milk", "Vitamin A & D Milk", etc.
    # Fix: Re-enable SNAP for products where name contains "vitamin" but also
    # contains food-indicator words (milk, juice, cereal, water, bread, etc.)
    print("\nFix 2: SNAP false-negatives (Vitamin D Milk, etc.)...")
    cur.execute("""
        UPDATE canonical_products
        SET snap_eligible = true
        WHERE snap_eligible = false
          AND (
            -- Vitamin D/A/C enriched foods (not supplement pills)
            (name ILIKE '%vitamin%' AND (
              name ILIKE '%milk%' OR name ILIKE '%juice%' OR name ILIKE '%water%'
              OR name ILIKE '%cereal%' OR name ILIKE '%bread%' OR name ILIKE '%yogurt%'
              OR name ILIKE '%cheese%' OR name ILIKE '%butter%' OR name ILIKE '%cream%'
              OR name ILIKE '%egg%' OR name ILIKE '%flour%' OR name ILIKE '%rice%'
              OR name ILIKE '%pasta%' OR name ILIKE '%soup%' OR name ILIKE '%sauce%'
              OR name ILIKE '%oil%' OR name ILIKE '%tea%' OR name ILIKE '%coffee%'
              OR name ILIKE '%chocolate%' OR name ILIKE '%protein%'
              OR name ILIKE '%snack%' OR name ILIKE '%cracker%' OR name ILIKE '%chip%'
              OR name ILIKE '%bar %' OR name ILIKE '%bars %' OR name ILIKE '%cookie%'
              OR name ILIKE '%fruit%' OR name ILIKE '%vegetable%'
              OR category IN ('milk', 'dairy', 'cereal', 'beverages', 'produce',
                              'bakery', 'frozen', 'snacks', 'pantry', 'deli',
                              'yogurt', 'cheese', 'butter', 'eggs', 'bread',
                              'juice', 'coffee', 'tea', 'rice', 'pasta')
            ))
            -- Also fix root beer/soda/cola (A&W Root Beer contains no alcohol)
            OR (name ILIKE '%root beer%' AND name NOT ILIKE '%hard%')
            OR (name ILIKE '%soda%' AND category IN ('soda', 'beverages'))
            OR (name ILIKE '%cola%' AND category IN ('soda', 'beverages'))
            -- Vodka sauce is food, not vodka
            OR (name ILIKE '%vodka%sauce%' OR name ILIKE '%vodka%pasta%')
            -- Wine vinegar is food
            OR (name ILIKE '%wine vinegar%' OR name ILIKE '%cooking wine%')
            -- Rum extract/cake is food
            OR (name ILIKE '%rum extract%' OR name ILIKE '%rum cake%' OR name ILIKE '%rum flavor%')
            -- Beer batter/bread is food
            OR (name ILIKE '%beer batter%' OR name ILIKE '%beer bread%')
          )
    """)
    snap_fixed = cur.rowcount
    conn.commit()
    print(f"  Fixed {snap_fixed} false-negative SNAP products")

    # ═══ FIX 3: Zero-price products — delete $0 price observations ═══
    print("\nFix 3: Zero-price observations...")
    cur.execute("""
        DELETE FROM price_observation
        WHERE price_cents = 0
    """)
    zero_deleted = cur.rowcount
    conn.commit()
    print(f"  Deleted {zero_deleted} zero-price observations")

    # ═══ FIX 4: Fill missing brands (6 Kroger products) ═══
    print("\nFix 4: Missing brands...")
    cur.execute("""
        UPDATE canonical_products
        SET brand = 'Kroger'
        WHERE (brand IS NULL OR brand = '')
          AND name ILIKE 'Kroger%'
    """)
    brands_fixed = cur.rowcount
    conn.commit()
    print(f"  Fixed {brands_fixed} missing brands")

    # ═══ FIX 5: Regenerate descriptions for fixed products ═══
    print("\nFix 5: Regenerating descriptions for fixed products...")
    cur.execute("""
        SELECT id, name, brand, category, size_value, size_unit
        FROM canonical_products
        WHERE description IS NULL OR description = ''
           OR id IN (SELECT id FROM canonical_products WHERE brand = 'Kroger' AND description NOT LIKE '%Kroger%')
    """)
    rows = cur.fetchall()
    updates = []
    for pid, name, brand, cat, sv, su in rows:
        parts = []
        if brand:
            parts.append(brand)
        if name:
            parts.append(name)
        base = " ".join(parts) if parts else "Product"
        if sv and su:
            sv_fmt = int(sv) if sv == int(sv) else sv
            desc = f"{base}, {sv_fmt} {su}."
        else:
            desc = f"{base}."
        if cat:
            desc += f" Category: {cat}."
        updates.append((desc, pid))

    if updates:
        psycopg2.extras.execute_batch(
            cur,
            "UPDATE canonical_products SET description = %s WHERE id = %s",
            updates,
            page_size=500,
        )
    conn.commit()
    print(f"  Updated {len(updates)} descriptions")

    elapsed = time.time() - t0
    print(f"\nAll fixes done in {elapsed:.1f}s")
    print(f"  Bad images cleared: {bad_img}")
    print(f"  SNAP false-negatives fixed: {snap_fixed}")
    print(f"  Zero prices deleted: {zero_deleted}")
    print(f"  Brands fixed: {brands_fixed}")
    print(f"  Descriptions updated: {len(updates)}")

    # ═══ VERIFY ═══
    print("\n=== VERIFICATION ===")
    cur.execute("SELECT COUNT(*) FROM canonical_products WHERE snap_eligible = true")
    print(f"  SNAP true: {cur.fetchone()[0]}")
    cur.execute("SELECT COUNT(*) FROM canonical_products WHERE snap_eligible = false")
    print(f"  SNAP false: {cur.fetchone()[0]}")
    cur.execute("SELECT COUNT(*) FROM price_observation WHERE price_cents = 0")
    print(f"  Zero prices remaining: {cur.fetchone()[0]}")
    cur.execute("SELECT COUNT(*) FROM canonical_products WHERE image_url IS NOT NULL AND image_url != '' AND image_url NOT LIKE 'http%'")
    print(f"  Bad image URLs remaining: {cur.fetchone()[0]}")
    cur.execute("SELECT COUNT(*) FROM canonical_products WHERE brand IS NULL OR brand = ''")
    print(f"  Missing brands remaining: {cur.fetchone()[0]}")

    cur.close()
    conn.close()


if __name__ == "__main__":
    main()
