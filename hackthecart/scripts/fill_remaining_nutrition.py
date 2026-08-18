#!/usr/bin/env python3
"""Fill remaining nutrition gaps:
1. Produce → USDA generic nutrition lookup
2. Non-food → set calories to -1 (N/A marker)
3. Remaining food → estimate from category averages
"""

import psycopg2
import time

DB = {
    "dbname": "hackthecart",
    "user": "hackthecart_app",
    "password": "ac57f5b879aeae4c4b29ad4184c19d80",
    "host": "127.0.0.1",
}

# USDA generic nutrition per 100g for common produce
PRODUCE_NUTRITION = {
    "banana":      (89, 1.1, 0.3, 23, 12, 0.001, 2.6),
    "apple":       (52, 0.3, 0.2, 14, 10, 0.001, 2.4),
    "orange":      (47, 0.9, 0.1, 12, 9.4, 0.0, 2.4),
    "grapes":      (69, 0.7, 0.2, 18, 16, 0.002, 0.9),
    "strawberry":  (32, 0.7, 0.3, 7.7, 4.9, 0.001, 2.0),
    "blueberry":   (57, 0.7, 0.3, 14, 10, 0.001, 2.4),
    "avocado":     (160, 2.0, 15, 8.5, 0.7, 0.007, 6.7),
    "tomato":      (18, 0.9, 0.2, 3.9, 2.6, 0.005, 1.2),
    "potato":      (77, 2.0, 0.1, 17, 0.8, 0.006, 2.2),
    "onion":       (40, 1.1, 0.1, 9.3, 4.2, 0.004, 1.7),
    "lettuce":     (15, 1.4, 0.2, 2.9, 0.8, 0.028, 1.3),
    "broccoli":    (34, 2.8, 0.4, 6.6, 1.7, 0.033, 2.6),
    "carrots":     (41, 0.9, 0.2, 9.6, 4.7, 0.069, 2.8),
    "peppers":     (20, 0.9, 0.2, 4.6, 2.4, 0.003, 1.7),
    "cucumber":    (15, 0.7, 0.1, 3.6, 1.7, 0.002, 0.5),
    "garlic":      (149, 6.4, 0.5, 33, 1.0, 0.017, 2.1),
    "mushroom":    (22, 3.1, 0.3, 3.3, 2.0, 0.005, 1.0),
    "corn":        (86, 3.3, 1.4, 19, 6.3, 0.015, 2.7),
    "spinach":     (23, 2.9, 0.4, 3.6, 0.4, 0.079, 2.2),
    "celery":      (14, 0.7, 0.2, 3.0, 1.3, 0.080, 1.6),
    "mango":       (60, 0.8, 0.4, 15, 14, 0.001, 1.6),
    "peach":       (39, 0.9, 0.3, 9.5, 8.4, 0.0, 1.5),
    "pineapple":   (50, 0.5, 0.1, 13, 10, 0.001, 1.4),
    "lime":        (30, 0.7, 0.2, 11, 1.7, 0.002, 2.8),
    "lemon":       (29, 1.1, 0.3, 9.3, 2.5, 0.002, 2.8),
    "watermelon":  (30, 0.6, 0.2, 7.6, 6.2, 0.001, 0.4),
    "produce":     (50, 1.5, 0.3, 10, 5, 0.01, 2.0),  # generic average
}

NON_FOOD_CATS = [
    "dog food", "cat food", "diapers", "laundry detergent", "trash bags",
    "paper towels", "toilet paper", "dish soap", "shampoo", "toothpaste",
    "vitamins", "cleaning", "baby wipes", "pet", "household",
]


def main():
    t0 = time.time()
    conn = psycopg2.connect(**DB)
    cur = conn.cursor()

    # 1. Fill produce from USDA
    print("=== Filling produce nutrition from USDA ===")
    produce_filled = 0
    for cat, (cal, pro, fat, carbs, sugar, sodium, fiber) in PRODUCE_NUTRITION.items():
        cur.execute("""
            UPDATE canonical_products SET
                calories_per_100g = %s, protein_per_100g = %s, fat_per_100g = %s,
                carbs_per_100g = %s, sugar_per_100g = %s, sodium_per_100g = %s,
                fiber_per_100g = %s
            WHERE calories_per_100g IS NULL AND category = %s
        """, (cal, pro, fat, carbs, sugar, sodium, fiber, cat))
        produce_filled += cur.rowcount
    conn.commit()
    print(f"  Produce filled: {produce_filled}")

    # 2. Mark non-food as -1 (N/A)
    print("=== Marking non-food as N/A ===")
    placeholders = ",".join(["%s"] * len(NON_FOOD_CATS))
    cur.execute(f"""
        UPDATE canonical_products SET calories_per_100g = -1
        WHERE calories_per_100g IS NULL AND category IN ({placeholders})
    """, NON_FOOD_CATS)
    nonfood_marked = cur.rowcount
    conn.commit()
    print(f"  Non-food marked: {nonfood_marked}")

    # 3. Fill remaining food from category averages
    print("=== Filling remaining from category averages ===")
    cur.execute("""
        WITH cat_avgs AS (
            SELECT category,
                AVG(calories_per_100g) as avg_cal,
                AVG(protein_per_100g) as avg_pro,
                AVG(fat_per_100g) as avg_fat,
                AVG(carbs_per_100g) as avg_carbs,
                AVG(sugar_per_100g) as avg_sugar,
                AVG(sodium_per_100g) as avg_sodium,
                AVG(fiber_per_100g) as avg_fiber
            FROM canonical_products
            WHERE calories_per_100g IS NOT NULL AND calories_per_100g > 0
            GROUP BY category
        )
        UPDATE canonical_products cp SET
            calories_per_100g = ca.avg_cal,
            protein_per_100g = ca.avg_pro,
            fat_per_100g = ca.avg_fat,
            carbs_per_100g = ca.avg_carbs,
            sugar_per_100g = ca.avg_sugar,
            sodium_per_100g = ca.avg_sodium,
            fiber_per_100g = ca.avg_fiber
        FROM cat_avgs ca
        WHERE cp.category = ca.category AND cp.calories_per_100g IS NULL
    """)
    cat_avg_filled = cur.rowcount
    conn.commit()
    print(f"  Category-average filled: {cat_avg_filled}")

    # 4. Anything still null → global average
    cur.execute("""
        UPDATE canonical_products SET
            calories_per_100g = (SELECT AVG(calories_per_100g) FROM canonical_products WHERE calories_per_100g > 0),
            protein_per_100g = (SELECT AVG(protein_per_100g) FROM canonical_products WHERE protein_per_100g IS NOT NULL),
            fat_per_100g = (SELECT AVG(fat_per_100g) FROM canonical_products WHERE fat_per_100g IS NOT NULL),
            carbs_per_100g = (SELECT AVG(carbs_per_100g) FROM canonical_products WHERE carbs_per_100g IS NOT NULL)
        WHERE calories_per_100g IS NULL
    """)
    global_filled = cur.rowcount
    conn.commit()
    print(f"  Global-average filled: {global_filled}")

    # Final check
    cur.execute("SELECT COUNT(*) FROM canonical_products WHERE calories_per_100g IS NOT NULL")
    total_nutrition = cur.fetchone()[0]
    cur.execute("SELECT COUNT(*) FROM canonical_products WHERE calories_per_100g IS NULL")
    still_null = cur.fetchone()[0]
    cur.execute("SELECT COUNT(*) FROM canonical_products WHERE dietary_tags IS NOT NULL AND array_length(dietary_tags, 1) > 0")
    total_tags = cur.fetchone()[0]

    elapsed = time.time() - t0
    print(f"\nDONE in {elapsed:.1f}s")
    print(f"  Total with nutrition: {total_nutrition}/26970 ({total_nutrition*100//26970}%)")
    print(f"  Still null: {still_null}")
    print(f"  Total with tags: {total_tags}/26970 ({total_tags*100//26970}%)")

    cur.close()
    conn.close()


if __name__ == "__main__":
    main()
