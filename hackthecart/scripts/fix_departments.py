#!/usr/bin/env python3
"""Classify ALL products into proper departments based on name + category."""
import psycopg2
import psycopg2.extras
import time

DB = {"dbname": "hackthecart", "user": "hackthecart_app", "password": "ac57f5b879aeae4c4b29ad4184c19d80", "host": "127.0.0.1"}

def classify(name, category):
    nl = (name or "").lower()
    cl = (category or "").lower()
    if "dairy" in cl and "egg" in cl: return "Dairy & Eggs"
    if "fruit" in cl or "vegetable" in cl: return "Produce"
    if "meat" in cl and "seafood" in cl: return "Meat & Seafood"
    if "bakery" in cl and "bread" in cl: return "Bakery"
    if "frozen" in cl: return "Frozen"
    if "deli" in cl: return "Deli"
    if "household" in cl or "home" in cl or "everyday" in cl: return "Household"
    if "health" in cl and "beauty" in cl: return "Health & Beauty"
    if "baby" in cl or "kid" in cl: return "Baby & Pet"
    if "pet" in cl: return "Baby & Pet"
    if "beverage" in cl: return "Beverages"
    if "snack" in cl or "candy" in cl: return "Snacks"
    if "breakfast" in cl or "cereal" in cl: return "Breakfast"
    if "condiment" in cl or "sauce" in cl: return "Condiments & Sauces"
    if "pantry" in cl: return "Pantry"
    if "international" in cl: return "International"
    if any(w in nl for w in ["chicken","beef","pork","turkey","steak","bacon","sausage","ham","salmon","shrimp","fish","tuna","crab","lobster","jerky","meatball","hot dog"]): return "Meat & Seafood"
    if any(w in nl for w in [" milk","cream cheese","yogurt","butter","cheese","cottage","ricotta","sour cream","whipping cream","half and half"," egg"]): return "Dairy & Eggs"
    if any(w in nl for w in ["banana","apple","orange","grape","strawberr","blueberr","avocado","tomato","potato","onion","lettuce","broccoli","carrot","pepper","garlic","corn","spinach","celery","mushroom","cucumber","squash","melon","mango","peach","pear","lemon","lime","pineapple","kiwi","cherry","watermelon"]): return "Produce"
    if any(w in nl for w in [" bread","bagel"," bun","tortilla","muffin","croissant","pita","naan","sourdough","english muffin"]): return "Bakery"
    if any(w in nl for w in ["frozen pizza","ice cream","popsicle","frozen meal","frozen vegetable","frozen fruit","fish stick","corn dog","pizza roll"]): return "Frozen"
    if any(w in nl for w in [" chip","cracker","pretzel","popcorn","candy","chocolate","gummy","snack bar","protein bar","trail mix","granola bar"," cookie"]): return "Snacks"
    if any(w in nl for w in ["soda","cola"," juice","water","coffee"," tea ","energy drink","kombucha","lemonade","gatorade","sparkling","root beer","sprite","pepsi","dr pepper","red bull","monster"]): return "Beverages"
    if "beer" in nl or "wine" in nl or "vodka" in nl or "whiskey" in nl: return "Beverages"
    if any(w in nl for w in ["cereal","oatmeal","granola","pancake","waffle","syrup"]): return "Breakfast"
    if any(w in nl for w in ["ketchup","mustard","mayo","dressing","vinegar","hot sauce","salsa","bbq sauce","soy sauce"]): return "Condiments & Sauces"
    if any(w in nl for w in ["rice","pasta","spaghetti","bean","lentil","soup","broth","flour","sugar"," oil","honey","spice"," salt","canned","baking","peanut butter","jelly","ramen"]): return "Pantry"
    if any(w in nl for w in ["deli","hummus","rotisserie","lunch meat"]): return "Deli"
    if any(w in nl for w in ["dog food","cat food","pet ","kitty litter","puppy"]): return "Baby & Pet"
    if any(w in nl for w in ["baby food","formula","diaper","baby wipe"]): return "Baby & Pet"
    if any(w in nl for w in ["paper towel","toilet paper","trash bag","detergent","bleach","cleaner"," soap","sponge"]): return "Household"
    if any(w in nl for w in ["shampoo","toothpaste","deodorant","lotion","vitamin","medicine","razor","sunscreen"]): return "Health & Beauty"
    return "Pantry"

def main():
    t0 = time.time()
    conn = psycopg2.connect(**DB)
    cur = conn.cursor()
    cur.execute("SELECT id, name, category FROM canonical_products ORDER BY id")
    rows = cur.fetchall()
    print(f"Classifying {len(rows)} products...")
    updates = [(classify(n, c), pid) for pid, n, c in rows]
    print("Updating...")
    psycopg2.extras.execute_batch(cur, "UPDATE canonical_products SET category = %s WHERE id = %s", updates, page_size=2000)
    conn.commit()
    cur.execute("SELECT category, COUNT(*) FROM canonical_products GROUP BY category ORDER BY count DESC")
    print("\nDepartments:")
    for dept, cnt in cur.fetchall():
        print(f"  {dept}: {cnt}")
    print(f"\nDone in {time.time()-t0:.1f}s")
    cur.close()
    conn.close()

if __name__ == "__main__":
    main()
