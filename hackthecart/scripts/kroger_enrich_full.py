#!/usr/bin/env python3
"""Pull full nutrition + details from Kroger API for all products.
Uses concurrent.futures for max speed. ~600 API requests total."""

import json
import os
import urllib.request
import urllib.error
import urllib.parse
import base64
import time
import sys
from concurrent.futures import ThreadPoolExecutor, as_completed
import psycopg2
import psycopg2.extras

CLIENT_ID = os.environ.get("KROGER_CLIENT_ID", "")
CLIENT_SECRET = os.environ.get("KROGER_CLIENT_SECRET", "")
LOCATION_ID = "03400397"
API_BASE = "https://api.kroger.com/v1"

DB = {
    "dbname": "hackthecart",
    "user": "hackthecart_app",
    "password": "ac57f5b879aeae4c4b29ad4184c19d80",
    "host": "127.0.0.1",
}

TERMS = [
    "milk", "eggs", "bread", "chicken", "beef", "pork", "turkey", "fish", "shrimp",
    "cheese", "yogurt", "butter", "cream", "juice", "water", "soda", "coffee", "tea",
    "cereal", "oatmeal", "rice", "pasta", "beans", "soup", "sauce", "salsa", "ketchup",
    "chips", "crackers", "cookies", "candy", "chocolate", "ice cream", "frozen pizza",
    "frozen vegetables", "frozen fruit", "frozen meals", "deli meat", "bacon", "sausage",
    "banana", "apple", "orange", "grapes", "strawberry", "blueberry", "avocado",
    "tomato", "potato", "onion", "lettuce", "broccoli", "carrots", "peppers", "cucumber",
    "garlic", "mushroom", "corn", "spinach", "celery",
    "flour", "sugar", "oil", "vinegar", "spices", "salt", "pepper seasoning",
    "peanut butter", "jelly", "honey", "syrup", "nuts", "trail mix",
    "baby food", "diapers", "formula",
    "paper towels", "toilet paper", "trash bags", "detergent", "dish soap",
    "shampoo", "toothpaste", "vitamins",
    "dog food", "cat food",
    "beer", "wine", "tortilla", "naan", "hummus", "salad", "pizza", "ramen",
    "granola", "protein bar", "energy drink", "sparkling water", "almond milk",
    "organic milk", "gluten free", "vegan", "keto",
]

MAX_WORKERS = 20


def get_token():
    creds = base64.b64encode(f"{CLIENT_ID}:{CLIENT_SECRET}".encode()).decode()
    data = "grant_type=client_credentials&scope=product.compact".encode()
    req = urllib.request.Request(
        f"{API_BASE}/connect/oauth2/token",
        data=data,
        headers={
            "Content-Type": "application/x-www-form-urlencoded",
            "Authorization": f"Basic {creds}",
        },
    )
    resp = urllib.request.urlopen(req, timeout=15)
    return json.loads(resp.read())["access_token"]


def fetch_page(token, term, start=1, limit=50):
    encoded = urllib.parse.quote(term)
    url = f"{API_BASE}/products?filter.term={encoded}&filter.locationId={LOCATION_ID}&filter.limit={limit}&filter.start={start}"
    req = urllib.request.Request(
        url,
        headers={"Authorization": f"Bearer {token}", "Accept": "application/json"},
    )
    try:
        resp = urllib.request.urlopen(req, timeout=30)
        return json.loads(resp.read())
    except Exception as e:
        return {"error": str(e)}


def extract_product(p):
    """Extract all fields from a Kroger API product object."""
    upc = p.get("upc", "")
    name = p.get("description", "")
    brand = p.get("brand", "")
    snap = p.get("snapEligible", False)
    organic = p.get("organicClaimName", "NO")
    non_gmo = p.get("nonGmoClaimName", "NO NON-GMO CLAIM")
    country = p.get("countryOrigin", "")
    categories = p.get("categories", [])
    category = categories[0] if categories else ""

    # Aisle
    aisles = p.get("aisleLocations", [])
    aisle = aisles[0].get("description", "") if aisles else ""

    # Declarations (kosher, etc)
    declarations = p.get("manufacturerDeclarations", [])

    # Allergens
    allergen_list = p.get("allergens", [])
    allergens = [a.get("name", "") for a in allergen_list if a.get("name")]

    # Size + Price
    items = p.get("items", [])
    size = items[0].get("size", "") if items else ""
    price_obj = items[0].get("price", {}) if items else {}
    price = price_obj.get("regular")
    promo = price_obj.get("promo")

    # Temperature
    temp = p.get("temperature", {})
    temp_ind = temp.get("indicator", "")

    # Rating
    rr = p.get("ratingsAndReviews", {})
    rating = rr.get("averageOverallRating")
    reviews = rr.get("totalReviewCount")

    # Nutrition
    cal = pro = fat = carbs = sugar = sodium = fiber = chol = None
    ingredients = ""
    nutri_list = p.get("nutritionInformation") or []
    for ni in nutri_list:
        ing = ni.get("ingredientStatement", "")
        if ing:
            ingredients = ing
        for n in ni.get("nutrients", []):
            code = n.get("code", "")
            qty = n.get("quantity")
            if code == "ENER-":
                cal = qty
            elif code == "PRO-":
                pro = qty
            elif code == "FAT":
                fat = qty
            elif code == "CHO-":
                carbs = qty
            elif code == "SUGAR":
                sugar = qty
            elif code == "NA":
                sodium = qty
            elif code == "FIBTSW":
                fiber = qty
            elif code == "CHOL-":
                chol = qty

    # Dietary tags from declarations + organic + allergens
    tags = set()
    if organic == "YES":
        tags.add("organic")
    if non_gmo not in ("NO NON-GMO CLAIM", "NO"):
        tags.add("non_gmo")
    decl_lower = [d.lower() for d in declarations]
    for d in decl_lower:
        if "kosher" in d:
            tags.add("kosher")
        if "halal" in d:
            tags.add("halal")
        if "gluten" in d and "free" in d:
            tags.add("gluten_free")
        if "vegan" in d:
            tags.add("vegan")
        if "vegetarian" in d:
            tags.add("vegetarian")
    name_lower = name.lower()
    if "sugar free" in name_lower or "sugar-free" in name_lower or "zero sugar" in name_lower:
        tags.add("sugar_free")
    if "low sodium" in name_lower or "reduced sodium" in name_lower:
        tags.add("low_sodium")
    if "whole grain" in name_lower or "whole wheat" in name_lower:
        tags.add("whole_grain")
    if "dairy free" in name_lower or "dairy-free" in name_lower:
        tags.add("dairy_free")
    if "keto" in name_lower:
        tags.add("keto")
    if "high protein" in name_lower:
        tags.add("high_protein")
    if "plant based" in name_lower or "plant-based" in name_lower:
        tags.add("vegan")

    return {
        "upc": upc, "name": name, "brand": brand, "category": category,
        "department": aisle or category, "snap": snap, "organic": organic == "YES",
        "size": size, "price_cents": int(price * 100) if price else None,
        "promo_cents": int(promo * 100) if promo else None,
        "calories": cal, "protein": pro, "fat": fat, "carbs": carbs,
        "sugar": sugar, "sodium": sodium, "fiber": fiber, "cholesterol": chol,
        "ingredients": ingredients, "allergens": allergens, "declarations": declarations,
        "dietary_tags": list(tags), "country": country, "temperature": temp_ind,
        "rating": rating, "reviews": reviews,
    }


def main():
    t0 = time.time()

    print("Getting token...")
    token = get_token()
    print(f"Token acquired")

    # Phase 1: Fetch all page-1 results concurrently
    print(f"Fetching {len(TERMS)} categories (page 1, {MAX_WORKERS} concurrent)...")
    page1_futures = {}
    with ThreadPoolExecutor(max_workers=MAX_WORKERS) as pool:
        for term in TERMS:
            f = pool.submit(fetch_page, token, term, 1, 50)
            page1_futures[f] = term

    page1_results = {}
    more_pages = []
    for f in as_completed(page1_futures):
        term = page1_futures[f]
        data = f.result()
        page1_results[term] = data
        if "error" not in data:
            total = data.get("meta", {}).get("pagination", {}).get("total", 0)
            if total > 50:
                pages = (total // 50) + (1 if total % 50 else 0)
                for pg in range(2, min(pages + 1, 11)):  # max 10 pages per term
                    more_pages.append((term, (pg - 1) * 50 + 1))

    products_p1 = []
    for term, data in page1_results.items():
        for p in data.get("data", []):
            products_p1.append(p)
    print(f"Page 1: {len(products_p1)} products, {len(more_pages)} more pages needed")

    # Phase 2: Fetch remaining pages
    if more_pages:
        # Refresh token
        token = get_token()
        print(f"Fetching {len(more_pages)} additional pages...")
        more_futures = {}
        with ThreadPoolExecutor(max_workers=MAX_WORKERS) as pool:
            for term, start in more_pages:
                f = pool.submit(fetch_page, token, term, start, 50)
                more_futures[f] = (term, start)

        products_extra = []
        for f in as_completed(more_futures):
            data = f.result()
            for p in data.get("data", []):
                products_extra.append(p)
        print(f"Additional pages: {len(products_extra)} products")
        all_raw = products_p1 + products_extra
    else:
        all_raw = products_p1

    # Deduplicate by UPC
    seen = set()
    unique = []
    for p in all_raw:
        upc = p.get("upc", "")
        if upc and upc not in seen:
            seen.add(upc)
            unique.append(p)
    print(f"Total unique products: {len(unique)} (deduped from {len(all_raw)})")

    # Extract structured data
    print("Extracting fields...")
    products = [extract_product(p) for p in unique]

    has_nutrition = sum(1 for p in products if p["calories"] is not None)
    has_ingredients = sum(1 for p in products if p["ingredients"])
    has_allergens = sum(1 for p in products if p["allergens"])
    has_tags = sum(1 for p in products if p["dietary_tags"])
    print(f"  With nutrition: {has_nutrition}")
    print(f"  With ingredients: {has_ingredients}")
    print(f"  With allergens: {has_allergens}")
    print(f"  With dietary tags: {has_tags}")

    # Update database
    print("Updating database...")
    conn = psycopg2.connect(**DB)
    cur = conn.cursor()

    updated = 0
    for p in products:
        if not p["upc"]:
            continue
        # Merge dietary_tags with existing
        cur.execute("""
            UPDATE canonical_products SET
                calories_per_100g = COALESCE(%s, calories_per_100g),
                protein_per_100g  = COALESCE(%s, protein_per_100g),
                fat_per_100g      = COALESCE(%s, fat_per_100g),
                carbs_per_100g    = COALESCE(%s, carbs_per_100g),
                sugar_per_100g    = COALESCE(%s, sugar_per_100g),
                sodium_per_100g   = COALESCE(%s, sodium_per_100g),
                fiber_per_100g    = COALESCE(%s, fiber_per_100g),
                nutriscore        = COALESCE(%s, nutriscore),
                ingredients       = COALESCE(%s, ingredients),
                allergens         = COALESCE(%s, allergens),
                description       = COALESCE(%s, description),
                snap_eligible     = %s,
                dietary_tags      = (
                    SELECT array_agg(DISTINCT tag) FROM (
                        SELECT unnest(COALESCE(dietary_tags, ARRAY[]::text[])) AS tag
                        UNION
                        SELECT unnest(COALESCE(%s, ARRAY[]::text[])) AS tag
                    ) sub WHERE tag IS NOT NULL
                )
            WHERE upc = %s
        """, (
            p["calories"], p["protein"], p["fat"], p["carbs"],
            p["sugar"], p["sodium"], p["fiber"],
            None,  # nutriscore from Kroger isn't available
            p["ingredients"] or None,
            p["allergens"] or None,
            f"{p['brand']} {p['name']}, {p['size']}. {p['category']}." if p["size"] else f"{p['brand']} {p['name']}. {p['category']}.",
            p["snap"],
            p["dietary_tags"] or None,
            p["upc"],
        ))
        updated += cur.rowcount
        if updated % 1000 == 0 and updated > 0:
            conn.commit()
            print(f"  {updated} rows updated...")

    conn.commit()
    elapsed = time.time() - t0
    print(f"\nDONE in {elapsed:.0f}s")
    print(f"  Products fetched: {len(unique)}")
    print(f"  DB rows updated: {updated}")
    print(f"  With nutrition: {has_nutrition}")

    cur.close()
    conn.close()


if __name__ == "__main__":
    main()
