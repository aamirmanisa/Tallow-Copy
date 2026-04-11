#!/usr/bin/env python3
"""Seed HackTheCart with realistic per-store product catalogs.
Each store has its own brands, inventory, and pricing."""
import json, subprocess, random, time, urllib.request

MEILI_KEY = "c299deec78c7b31d3d0db75b5aa25c5c"
MEILI_URL = "http://127.0.0.1:7700"
IMG = "https://img.spoonacular.com/ingredients_500x500"

# Store-brand mapping: store_id → (store_name, store_brand, price_tier)
# price_tier: 0.85=budget, 1.0=mid, 1.15=premium
STORES = {
    "heb":          ("H-E-B",         "H-E-B",           0.95),
    "kroger":       ("Kroger",        "Kroger",           1.00),
    "walmart":      ("Walmart",       "Great Value",      0.88),
    "target":       ("Target",        "Good & Gather",    1.05),
    "aldi":         ("Aldi",          "Friendly Farms",   0.82),
    "sams":         ("Sam's Club",    "Member's Mark",    0.78),
    "costco":       ("Costco",        "Kirkland",         0.75),
    "wholefoods":   ("Whole Foods",   "365",              1.20),
    "sprouts":      ("Sprouts",       "Sprouts",          1.10),
    "traderjoes":   ("Trader Joe's",  "Trader Joe's",     0.98),
    "fiesta":       ("Fiesta Mart",   "Fiesta",           0.90),
    "hmart":        ("H Mart",        "Pulmuone",         1.05),
    "centralmarket":("Central Market","Central Market",   1.25),
}

# Product templates: (name_template, category, cat_path, img, base_price_cents,
#   serving, cal, fat, carb, protein, sugar, sodium, ingredients, allergens,
#   tags, sizes_dict, stores_that_carry)
# sizes_dict: {"default": "1 gal", "costco": "2x1 gal", "sams": "2x1 gal"}
# stores_that_carry: None = all, or list of store_ids

PRODUCTS = [
    # === DAIRY ===
    ("{brand} Whole Milk", "dairy", "dairy.milk", "milk.jpg", 389,
     "1 cup (240ml)", 150, 8, 12, 8, 12, 105,
     "Grade A pasteurized whole milk, vitamin D3.", "milk", "",
     {"default": "1 gal", "costco": "2x1 gal", "sams": "2x1 gal", "aldi": "1 gal", "hmart": "0.5 gal"},
     None),

    ("{brand} 2% Reduced Fat Milk", "dairy", "dairy.milk", "milk.jpg", 359,
     "1 cup (240ml)", 120, 5, 12, 8, 12, 120,
     "Grade A pasteurized reduced fat milk, vitamin A palmitate, vitamin D3.", "milk", "",
     {"default": "1 gal", "costco": "2x1 gal", "sams": "2x1 gal"},
     ["heb","kroger","walmart","target","aldi","costco","sams","wholefoods","sprouts","fiesta"]),

    ("{brand} Organic Whole Milk", "dairy", "dairy.milk", "milk.jpg", 599,
     "1 cup (240ml)", 150, 8, 12, 8, 12, 125,
     "Organic grade A pasteurized whole milk, vitamin D3.", "milk", "organic",
     {"default": "64 fl oz", "costco": "3x64 fl oz"},
     ["heb","kroger","walmart","target","wholefoods","sprouts","traderjoes","centralmarket"]),

    ("{brand} Oat Milk Original", "dairy", "dairy.milk", "milk.jpg", 449,
     "1 cup (240ml)", 120, 5, 16, 3, 7, 100,
     "Oat base (water, oats), rapeseed oil, calcium carbonate, tricalcium phosphate, sea salt, vitamins (D2, riboflavin, B12).", "", "vegan",
     {"default": "64 fl oz"},
     ["heb","kroger","walmart","target","wholefoods","sprouts","traderjoes","centralmarket"]),

    ("{brand} Large White Eggs Grade A", "dairy", "dairy.eggs", "egg.jpg", 389,
     "1 egg (50g)", 70, 4.5, 0, 6, 0, 65,
     "Fresh grade A large eggs.", "eggs", "",
     {"default": "12 ct", "costco": "5 dozen", "sams": "5 dozen", "aldi": "12 ct"},
     None),

    ("{brand} Cage-Free Large Brown Eggs", "dairy", "dairy.eggs", "egg.jpg", 549,
     "1 egg (50g)", 80, 5, 1, 6, 0, 70,
     "Cage-free grade A large brown eggs from hens fed an all-vegetarian diet.", "eggs", "",
     {"default": "12 ct", "costco": "24 ct"},
     ["heb","kroger","walmart","target","wholefoods","sprouts","traderjoes","centralmarket"]),

    ("{brand} Unsalted Butter", "dairy", "dairy.butter", "butter-sliced.jpg", 499,
     "1 tbsp (14g)", 100, 11, 0, 0, 0, 0,
     "Pasteurized cream (milk). Natural flavors.", "milk", "",
     {"default": "16 oz (4 sticks)", "costco": "4 lb", "sams": "4 lb"},
     None),

    ("{brand} Plain Greek Yogurt Nonfat", "dairy", "dairy.yogurt", "plain-yogurt.jpg", 549,
     "3/4 cup (170g)", 90, 0, 5, 18, 5, 65,
     "Grade A pasteurized skimmed milk, live active yogurt cultures (L. Bulgaricus, S. Thermophilus, L. Acidophilus, Bifidus, L. Casei).", "milk", "",
     {"default": "32 oz", "costco": "3x32 oz"},
     ["heb","kroger","walmart","target","wholefoods","sprouts","traderjoes","centralmarket","aldi"]),

    ("{brand} Shredded Mozzarella Cheese", "dairy", "dairy.cheese", "mozzarella.png", 349,
     "1/4 cup (28g)", 80, 5, 1, 7, 0, 200,
     "Low-moisture part-skim mozzarella cheese (pasteurized part-skim milk, cheese culture, salt, enzymes), potato starch, cellulose powder, natamycin.", "milk", "",
     {"default": "8 oz", "costco": "2.5 lb", "sams": "2 lb"},
     None),

    ("{brand} Cream Cheese", "dairy", "dairy.cheese", "cream-cheese.jpg", 299,
     "1 oz (28g)", 90, 9, 1, 2, 1, 100,
     "Pasteurized nonfat milk and milkfat, whey protein concentrate, cheese culture, salt, stabilizers (xanthan and/or carob bean and/or guar gums).", "milk", "",
     {"default": "8 oz", "costco": "3 lb"},
     ["heb","kroger","walmart","target","aldi","wholefoods","sprouts","traderjoes","fiesta","costco"]),

    ("{brand} Heavy Whipping Cream", "dairy", "dairy.cream", "milk.jpg", 399,
     "1 tbsp (15ml)", 50, 5, 0, 0, 0, 5,
     "Heavy cream, polysorbate 80, carrageenan.", "milk", "",
     {"default": "16 fl oz", "costco": "32 fl oz"},
     ["heb","kroger","walmart","target","wholefoods","sprouts","fiesta","costco","sams"]),

    ("{brand} Sour Cream", "dairy", "dairy.cream", "sour-cream.jpg", 249,
     "2 tbsp (30g)", 60, 5, 1, 1, 1, 15,
     "Grade A cultured pasteurized cream, enzymes.", "milk", "",
     {"default": "16 oz"},
     ["heb","kroger","walmart","target","aldi","wholefoods","sprouts","fiesta","traderjoes"]),

    ("{brand} Cottage Cheese 4% Milkfat", "dairy", "dairy.cheese", "cottage-cheese.jpg", 399,
     "1/2 cup (113g)", 110, 5, 3, 13, 3, 390,
     "Cultured pasteurized grade A skim milk, cream, salt, vitamin A palmitate.", "milk", "",
     {"default": "24 oz"},
     ["heb","kroger","walmart","target","wholefoods","sprouts","aldi"]),

    # === PRODUCE ===
    ("Bananas", "produce", "produce.fruit", "bananas.jpg", 59,
     "1 medium (118g)", 105, 0.4, 27, 1.3, 14, 1,
     "Fresh bananas.", "", "vegan,gluten-free",
     {"default": "per lb"},
     None),

    ("{brand} Organic Baby Spinach", "produce", "produce.leafy", "spinach.jpg", 399,
     "3 cups (85g)", 20, 0, 3, 2, 0, 65,
     "Organic baby spinach.", "", "vegan,gluten-free,organic",
     {"default": "5 oz", "costco": "16 oz"},
     ["heb","kroger","walmart","target","wholefoods","sprouts","traderjoes","centralmarket","costco"]),

    ("Hass Avocados", "produce", "produce.fruit", "avocado.jpg", 129,
     "1/3 medium (50g)", 80, 7, 4, 1, 0.3, 4,
     "Fresh Hass avocados.", "", "vegan,gluten-free",
     {"default": "each", "costco": "6 ct bag", "sams": "6 ct bag"},
     None),

    ("Yellow Onions", "produce", "produce.vegetable", "white-onion.jpg", 99,
     "1 medium (110g)", 44, 0.1, 10, 1.2, 4.7, 4,
     "Fresh yellow onions.", "", "vegan,gluten-free",
     {"default": "3 lb bag", "costco": "10 lb bag"},
     None),

    ("Fresh Garlic", "produce", "produce.vegetable", "garlic.jpg", 59,
     "3 cloves (9g)", 13, 0, 3, 0.6, 0.1, 2,
     "Fresh garlic.", "", "vegan,gluten-free",
     {"default": "1 head"},
     None),

    ("Roma Tomatoes", "produce", "produce.vegetable", "roma-tomatoes.jpg", 149,
     "1 medium (62g)", 11, 0.1, 2.4, 0.6, 1.6, 3,
     "Fresh Roma tomatoes.", "", "vegan,gluten-free",
     {"default": "per lb"},
     None),

    ("Red Bell Peppers", "produce", "produce.vegetable", "red-pepper.jpg", 149,
     "1 medium (149g)", 37, 0.4, 7, 1.2, 5, 5,
     "Fresh red bell peppers.", "", "vegan,gluten-free",
     {"default": "each", "costco": "6 ct"},
     None),

    ("Russet Potatoes", "produce", "produce.vegetable", "sweet-potato.jpg", 399,
     "1 medium (148g)", 110, 0, 26, 3, 1, 8,
     "Fresh russet potatoes.", "", "vegan,gluten-free",
     {"default": "5 lb bag", "costco": "10 lb bag", "sams": "10 lb bag"},
     None),

    ("Fresh Broccoli Crowns", "produce", "produce.vegetable", "broccoli.jpg", 199,
     "1 cup chopped (91g)", 31, 0.3, 6, 2.6, 1.5, 30,
     "Fresh broccoli crowns.", "", "vegan,gluten-free",
     {"default": "per lb"},
     None),

    ("Strawberries", "produce", "produce.fruit", "strawberries.jpg", 399,
     "8 medium (144g)", 46, 0.4, 11, 1, 7, 1,
     "Fresh strawberries.", "", "vegan,gluten-free",
     {"default": "1 lb", "costco": "2 lb"},
     None),

    ("Blueberries", "produce", "produce.fruit", "blueberries.jpg", 349,
     "1 cup (148g)", 84, 0.5, 21, 1.1, 15, 1,
     "Fresh blueberries.", "", "vegan,gluten-free",
     {"default": "6 oz", "costco": "18 oz"},
     None),

    ("Lemons", "produce", "produce.fruit", "lemons.jpg", 59,
     "1 medium (58g)", 17, 0.2, 5.4, 0.6, 1.5, 1,
     "Fresh lemons.", "", "vegan,gluten-free",
     {"default": "each", "costco": "5 lb bag"},
     None),

    ("Carrots", "produce", "produce.vegetable", "carrots.jpg", 199,
     "1 medium (61g)", 25, 0.1, 6, 0.6, 2.9, 42,
     "Fresh carrots.", "", "vegan,gluten-free",
     {"default": "2 lb bag", "costco": "10 lb bag"},
     None),

    ("Sweet Potatoes", "produce", "produce.vegetable", "sweet-potato.jpg", 129,
     "1 medium (130g)", 103, 0.1, 24, 2.3, 7.4, 41,
     "Fresh sweet potatoes.", "", "vegan,gluten-free",
     {"default": "per lb"},
     None),

    ("Celery", "produce", "produce.vegetable", "celery.jpg", 199,
     "2 stalks (110g)", 15, 0.2, 3, 0.7, 1.4, 80,
     "Fresh celery.", "", "vegan,gluten-free",
     {"default": "1 bunch"},
     None),

    # === MEAT & SEAFOOD ===
    ("{brand} Boneless Skinless Chicken Breast", "meat", "meat.poultry", "chicken-breast.jpg", 399,
     "4 oz (112g)", 110, 1, 0, 23, 0, 210,
     "Boneless skinless chicken breast with rib meat. Contains up to 15% solution.", "", "",
     {"default": "per lb", "costco": "6.5 lb", "sams": "6 lb"},
     None),

    ("{brand} Ground Beef 80/20", "meat", "meat.beef", "ground-beef.jpg", 549,
     "4 oz (112g)", 280, 23, 0, 17, 0, 75,
     "Ground beef.", "", "",
     {"default": "1 lb", "costco": "4 lb", "sams": "3 lb"},
     ["heb","kroger","walmart","target","costco","sams","wholefoods","sprouts","fiesta","aldi"]),

    ("{brand} 93/7 Ground Turkey", "meat", "meat.poultry", "turkey-breast.jpg", 499,
     "4 oz (112g)", 160, 8, 0, 22, 0, 90,
     "Ground turkey.", "", "",
     {"default": "1 lb", "costco": "4 lb"},
     ["heb","kroger","walmart","target","wholefoods","sprouts","aldi","costco"]),

    ("Fresh Atlantic Salmon Fillet", "meat", "meat.seafood", "salmon.jpg", 999,
     "4 oz (112g)", 208, 13, 0, 20, 0, 59,
     "Fresh Atlantic salmon. Farm raised. Color added.", "fish", "",
     {"default": "per lb", "costco": "3 lb fillet"},
     ["heb","kroger","walmart","target","costco","sams","wholefoods","sprouts","hmart","centralmarket"]),

    ("{brand} Hickory Smoked Bacon", "meat", "meat.pork", "bacon.jpg", 699,
     "2 pan-fried slices (17g)", 80, 7, 0, 4, 0, 260,
     "Cured with water, salt, sugar, sodium phosphate, sodium ascorbate, sodium nitrite. Smoke flavoring added.", "", "",
     {"default": "16 oz", "costco": "4x16 oz"},
     None),

    ("Raw Shrimp 21-25 ct Shell-On", "meat", "meat.seafood", "shrimp.jpg", 899,
     "4 oz (112g)", 120, 2, 1, 23, 0, 170,
     "Shrimp, salt, sodium tripolyphosphate (to retain moisture).", "shellfish", "",
     {"default": "1 lb", "costco": "2 lb"},
     ["heb","kroger","walmart","target","costco","sams","wholefoods","hmart","fiesta"]),

    ("{brand} Italian Sausage Links", "meat", "meat.pork", "italian-sausage.jpg", 549,
     "1 link (84g)", 260, 22, 2, 14, 2, 700,
     "Pork, water, corn syrup, seasoning (salt, spices, paprika, sugar, garlic powder, onion powder), BHA, propyl gallate, citric acid.", "", "",
     {"default": "19 oz"},
     ["heb","kroger","walmart","target","sprouts","fiesta","costco"]),

    # === BAKERY ===
    ("{brand} Honey Wheat Bread", "bakery", "bakery.bread", "whole-wheat-bread.jpg", 369,
     "1 slice (26g)", 60, 1, 12, 3, 2, 110,
     "Unbleached enriched flour (wheat flour, malted barley flour, niacin, reduced iron, thiamin mononitrate, riboflavin, folic acid), water, honey, wheat gluten, yeast, sugar, butter (cream, salt), salt, soybean oil.", "wheat,milk,soy", "",
     {"default": "20 oz"},
     ["heb","kroger","walmart","target","aldi","wholefoods","sprouts","fiesta"]),

    ("{brand} Corn Tortillas", "bakery", "bakery.tortillas", "corn-tortillas.jpg", 279,
     "2 tortillas (52g)", 100, 1, 22, 2, 0, 10,
     "Ground corn treated with lime, water, cellulose gum, propionic acid, benzoic acid, phosphoric acid, guar gum.", "", "gluten-free",
     {"default": "30 ct"},
     None),

    ("{brand} Flour Tortillas 8-inch", "bakery", "bakery.tortillas", "flour-tortillas.jpg", 349,
     "1 tortilla (44g)", 140, 3.5, 23, 3, 1, 360,
     "Enriched bleached wheat flour (wheat flour, niacin, reduced iron, thiamin mononitrate, riboflavin, folic acid), water, vegetable shortening (interesterified soybean oil, hydrogenated soybean oil), sugar, salt, leavening (sodium aluminum sulfate, sodium bicarbonate, corn starch, monocalcium phosphate, calcium sulfate), dough conditioners.", "wheat", "",
     {"default": "10 ct", "costco": "36 ct"},
     None),

    ("{brand} Hamburger Buns", "bakery", "bakery.bread", "hot-dog-buns.jpg", 279,
     "1 bun (43g)", 120, 2, 22, 4, 3, 200,
     "Enriched wheat flour (wheat flour, malted barley flour, niacin, reduced iron, thiamine mononitrate, riboflavin, folic acid), water, high fructose corn syrup, soybean oil, yeast, salt, wheat gluten, dough conditioners, calcium sulfate.", "wheat,soy", "",
     {"default": "8 ct", "costco": "24 ct"},
     ["heb","kroger","walmart","target","aldi","sams","fiesta","costco"]),

    # === PANTRY ===
    ("{brand} Creamy Peanut Butter", "pantry", "pantry.spreads", "peanut-butter.jpg", 399,
     "2 tbsp (33g)", 190, 16, 8, 7, 3, 140,
     "Roasted peanuts, sugar, molasses, fully hydrogenated vegetable oils (rapeseed, soybean), mono and diglycerides, salt.", "peanuts", "",
     {"default": "16 oz", "costco": "2x48 oz", "sams": "2x40 oz"},
     None),

    ("{brand} Spaghetti Pasta", "pantry", "pantry.pasta", "spaghetti.jpg", 149,
     "2 oz dry (56g)", 200, 1, 42, 7, 2, 0,
     "Semolina (wheat), durum wheat flour, niacin, ferrous sulfate (iron), thiamin mononitrate, riboflavin, folic acid.", "wheat", "",
     {"default": "16 oz", "costco": "6 lb"},
     None),

    ("{brand} Marinara Pasta Sauce", "pantry", "pantry.sauce", "tomato-paste.jpg", 349,
     "1/2 cup (125g)", 70, 3, 9, 2, 6, 460,
     "Tomato puree (water, tomato paste), diced tomatoes in juice, sugar, soybean oil, salt, dehydrated onions, extra virgin olive oil, spices, dehydrated garlic, citric acid.", "", "",
     {"default": "24 oz"},
     None),

    ("{brand} Black Beans", "pantry", "pantry.canned", "black-beans.jpg", 109,
     "1/2 cup (130g)", 110, 0, 20, 7, 0, 380,
     "Prepared black beans, water, salt, calcium chloride, calcium disodium EDTA (to promote color retention).", "", "vegan,gluten-free",
     {"default": "15 oz", "costco": "8x15 oz"},
     None),

    ("{brand} Diced Tomatoes", "pantry", "pantry.canned", "tomato.jpg", 129,
     "1/2 cup (121g)", 30, 0, 6, 1, 3, 290,
     "Tomatoes, tomato juice, salt, calcium chloride, citric acid.", "", "vegan,gluten-free",
     {"default": "14.5 oz", "costco": "8x14.5 oz"},
     None),

    ("{brand} Chicken Broth Low Sodium", "pantry", "pantry.broth", "chicken-broth.png", 279,
     "1 cup (240ml)", 10, 0.5, 1, 1, 1, 440,
     "Chicken stock, salt, natural flavoring, chicken fat, yeast extract, water, carrot juice concentrate, celery juice concentrate, onion juice concentrate.", "", "gluten-free",
     {"default": "32 oz"},
     ["heb","kroger","walmart","target","wholefoods","sprouts","traderjoes","fiesta","aldi"]),

    ("{brand} Extra Virgin Olive Oil", "pantry", "pantry.oil", "olive-oil.jpg", 699,
     "1 tbsp (15ml)", 120, 14, 0, 0, 0, 0,
     "Extra virgin olive oil.", "", "vegan,gluten-free",
     {"default": "17 fl oz", "costco": "2 L", "sams": "68 fl oz"},
     None),

    ("{brand} Long Grain White Rice", "pantry", "pantry.grain", "rice.jpg", 299,
     "1/4 cup dry (45g)", 160, 0, 36, 3, 0, 0,
     "Enriched long grain rice (rice, iron (ferric orthophosphate), niacin, thiamin mononitrate, folic acid).", "", "vegan,gluten-free",
     {"default": "2 lb", "costco": "25 lb", "sams": "25 lb", "hmart": "15 lb"},
     None),

    ("{brand} Raw Honey", "pantry", "pantry.sweetener", "honey.jpg", 799,
     "1 tbsp (21g)", 60, 0, 17, 0, 17, 0,
     "100% pure raw unfiltered honey.", "", "gluten-free",
     {"default": "16 oz", "costco": "3 lb"},
     ["heb","kroger","walmart","target","wholefoods","sprouts","traderjoes","centralmarket","costco"]),

    ("{brand} All-Purpose Flour", "pantry", "pantry.baking", "flour.jpg", 399,
     "1/4 cup (30g)", 110, 0, 23, 4, 0, 0,
     "Unbleached hard red wheat flour, malted barley flour, niacin, reduced iron, thiamin mononitrate, riboflavin, folic acid.", "wheat", "",
     {"default": "5 lb", "costco": "25 lb"},
     None),

    ("{brand} Granulated Sugar", "pantry", "pantry.baking", "white-sugar.jpg", 349,
     "1 tsp (4g)", 15, 0, 4, 0, 4, 0,
     "Cane sugar.", "", "vegan,gluten-free",
     {"default": "4 lb", "costco": "10 lb"},
     None),

    ("{brand} Canola Oil", "pantry", "pantry.oil", "vegetable-oil.jpg", 399,
     "1 tbsp (14g)", 120, 14, 0, 0, 0, 0,
     "100% pure canola oil.", "", "vegan,gluten-free",
     {"default": "48 fl oz"},
     ["heb","kroger","walmart","target","aldi","fiesta","sams"]),

    ("{brand} Soy Sauce", "pantry", "pantry.condiment", "soy-sauce.jpg", 299,
     "1 tbsp (15ml)", 10, 0, 1, 1, 0, 920,
     "Water, wheat, soybeans, salt, sodium benzoate (less than 1/10 of 1% as a preservative).", "wheat,soy", "",
     {"default": "10 fl oz", "costco": "1.6 L", "hmart": "1.8 L"},
     None),

    ("{brand} Apple Cider Vinegar", "pantry", "pantry.vinegar", "apple-cider-vinegar.jpg", 399,
     "1 tbsp (15ml)", 0, 0, 0, 0, 0, 0,
     "Organic raw apple cider vinegar, diluted with water to 5% acidity.", "", "vegan,gluten-free,organic",
     {"default": "16 fl oz", "costco": "32 fl oz"},
     ["heb","kroger","walmart","target","wholefoods","sprouts","traderjoes","centralmarket","costco"]),

    # === SNACKS ===
    ("{brand} Classic Potato Chips", "snacks", "snacks.chips", "potato-chips.jpg", 449,
     "15 chips (28g)", 160, 10, 15, 2, 1, 170,
     "Potatoes, vegetable oil (sunflower, corn, and/or canola oil), salt.", "", "",
     {"default": "8 oz", "costco": "16 oz"},
     None),

    ("{brand} Trail Mix", "snacks", "snacks.nuts", "almonds.jpg", 599,
     "3 tbsp (30g)", 150, 9, 13, 5, 8, 35,
     "Peanuts, raisins, milk chocolate candies (sugar, chocolate, cocoa butter, skim milk, milkfat, lactose, soy lecithin, salt, artificial colors), sunflower seeds, almonds.", "peanuts,milk,soy,tree nuts", "",
     {"default": "26 oz", "costco": "4 lb"},
     ["heb","kroger","walmart","target","costco","sams","wholefoods","sprouts","aldi"]),

    ("{brand} Classic Hummus", "snacks", "snacks.dip", "hummus.jpg", 449,
     "2 tbsp (28g)", 70, 5, 4, 2, 0, 130,
     "Chickpeas (garbanzo beans), water, tahini (ground sesame seeds), soybean oil, garlic, salt, citric acid, potassium sorbate (to maintain freshness).", "sesame", "",
     {"default": "10 oz"},
     ["heb","kroger","walmart","target","wholefoods","sprouts","traderjoes","centralmarket","costco","aldi"]),

    ("{brand} Cheddar Crackers", "snacks", "snacks.crackers", "crackers.jpg", 349,
     "27 crackers (30g)", 150, 8, 17, 3, 0, 230,
     "Enriched flour (wheat flour, niacin, reduced iron, vitamin B1, vitamin B2, folic acid), vegetable oil (high oleic soybean, soybean, palm, canola), cheese made with skim milk (skim milk, whey protein, salt, cheese cultures, enzymes, annatto extract color), salt, paprika, yeast, paprika oleoresin, soy lecithin.", "wheat,milk,soy", "",
     {"default": "12.4 oz"},
     ["heb","kroger","walmart","target","aldi","fiesta","costco","sams"]),

    # === BEVERAGES ===
    ("{brand} 100% Orange Juice No Pulp", "beverages", "beverages.juice", "orange-juice.jpg", 449,
     "8 fl oz (240ml)", 110, 0, 26, 2, 22, 0,
     "100% pure pasteurized orange juice.", "", "gluten-free",
     {"default": "52 fl oz"},
     ["heb","kroger","walmart","target","wholefoods","sprouts","traderjoes","aldi","fiesta"]),

    ("{brand} Medium Roast Ground Coffee", "beverages", "beverages.coffee", "coffee-beans.jpg", 899,
     "6 fl oz brewed", 0, 0, 0, 0, 0, 0,
     "100% Arabica coffee.", "", "vegan,gluten-free",
     {"default": "30.5 oz", "costco": "3 lb"},
     None),

    ("{brand} Purified Drinking Water", "beverages", "beverages.water", "water.jpg", 399,
     "16.9 fl oz", 0, 0, 0, 0, 0, 0,
     "Purified water. Enhanced with minerals for taste.", "", "vegan,gluten-free",
     {"default": "40-pack 16.9 fl oz", "costco": "40-pack", "sams": "40-pack"},
     None),

    ("{brand} Apple Juice", "beverages", "beverages.juice", "apple-juice.jpg", 299,
     "8 fl oz (240ml)", 120, 0, 28, 0, 28, 15,
     "Apple juice from concentrate (filtered water, apple juice concentrate), ascorbic acid (vitamin C).", "", "gluten-free",
     {"default": "64 fl oz"},
     ["heb","kroger","walmart","target","aldi","fiesta","traderjoes","sprouts"]),

    # === FROZEN ===
    ("{brand} Vanilla Ice Cream", "frozen", "frozen.dessert", "vanilla-ice-cream.jpg", 549,
     "2/3 cup (98g)", 210, 11, 24, 4, 20, 80,
     "Milk, cream, sugar, skim milk, egg yolks, natural vanilla flavor, natural flavors.", "milk,eggs", "",
     {"default": "1.5 qt", "costco": "2x1.5 qt"},
     ["heb","kroger","walmart","target","wholefoods","sprouts","aldi","fiesta","traderjoes"]),

    ("{brand} Frozen Mixed Vegetables", "frozen", "frozen.vegetables", "peas.jpg", 179,
     "2/3 cup (85g)", 50, 0, 9, 2, 2, 25,
     "Corn, green beans, peas, carrots, lima beans.", "", "vegan,gluten-free",
     {"default": "16 oz", "costco": "5 lb"},
     None),

    ("{brand} Chicken Nuggets", "frozen", "frozen.prepared", "chicken-nuggets.jpg", 799,
     "5 nuggets (89g)", 240, 15, 14, 12, 0, 480,
     "Chicken, water, seasoning (salt, sodium phosphate), wheat flour, corn starch, salt, baking powder, spices, onion powder. Battered and breaded.", "wheat", "",
     {"default": "32 oz", "costco": "5 lb"},
     ["heb","kroger","walmart","target","costco","sams","aldi","fiesta"]),

    ("{brand} Pepperoni Frozen Pizza", "frozen", "frozen.prepared", "spaghetti.jpg", 649,
     "1/6 pizza (139g)", 310, 13, 36, 13, 6, 750,
     "Enriched flour (wheat flour, malted barley flour, niacin, reduced iron, thiamin mononitrate, riboflavin, folic acid), water, reduced fat mozzarella cheese, pepperoni, tomato paste, sugar, soybean oil, yeast, salt, spices.", "wheat,milk,soy", "",
     {"default": "27.5 oz"},
     ["heb","kroger","walmart","target","aldi","fiesta","costco"]),

    # === CEREAL & BREAKFAST ===
    ("{brand} Honey Oat Cereal", "cereal", "cereal.cold", "cheerios.jpg", 399,
     "1 cup (28g)", 110, 1.5, 22, 2, 9, 190,
     "Whole grain oats, sugar, oat bran, corn starch, honey, brown sugar syrup, salt, tripotassium phosphate, canola oil, natural almond flavor, vitamin E.", "wheat", "",
     {"default": "12 oz", "costco": "2x27.2 oz"},
     None),

    ("{brand} Old Fashioned Rolled Oats", "cereal", "cereal.hot", "rolled-oats.jpg", 349,
     "1/2 cup dry (40g)", 150, 3, 27, 5, 1, 0,
     "100% whole grain rolled oats.", "", "gluten-free",
     {"default": "18 oz", "costco": "10 lb"},
     None),

    ("{brand} Pure Maple Syrup", "cereal", "cereal.topping", "maple-syrup.png", 999,
     "1/4 cup (60ml)", 210, 0, 53, 0, 48, 5,
     "100% pure maple syrup. Grade A amber color, rich taste.", "", "",
     {"default": "12 fl oz", "costco": "33.8 fl oz"},
     ["heb","kroger","walmart","target","wholefoods","sprouts","traderjoes","centralmarket","costco"]),

    # === CONDIMENTS ===
    ("{brand} Tomato Ketchup", "condiments", "condiments.sauce", "ketchup.jpg", 299,
     "1 tbsp (17g)", 20, 0, 5, 0, 4, 160,
     "Tomato concentrate from red ripe tomatoes, distilled vinegar, high fructose corn syrup, corn syrup, salt, spice, onion powder, natural flavoring.", "", "",
     {"default": "20 oz", "costco": "2x44 oz"},
     None),

    ("{brand} Yellow Mustard", "condiments", "condiments.sauce", "mustard.jpg", 169,
     "1 tsp (5g)", 0, 0, 0, 0, 0, 55,
     "Distilled vinegar, water, #1 grade mustard seed, salt, turmeric, paprika, spice, natural flavors, garlic powder.", "", "vegan,gluten-free",
     {"default": "14 oz"},
     None),

    ("{brand} Real Mayonnaise", "condiments", "condiments.sauce", "mayonnaise.jpg", 499,
     "1 tbsp (13g)", 90, 10, 0, 0, 0, 90,
     "Soybean oil, water, whole eggs and egg yolks, vinegar, salt, sugar, lemon juice concentrate, calcium disodium EDTA (used to protect quality), natural flavors.", "eggs,soy", "",
     {"default": "30 fl oz", "costco": "2x30 fl oz"},
     None),

    ("{brand} Sriracha Chili Sauce", "condiments", "condiments.sauce", "tabasco.jpg", 399,
     "1 tsp (5g)", 5, 0, 1, 0, 1, 80,
     "Chili, sugar, salt, garlic, distilled vinegar, potassium sorbate, sodium bisulfite as preservatives, xanthan gum.", "", "",
     {"default": "17 oz"},
     ["heb","kroger","walmart","target","wholefoods","sprouts","hmart","fiesta","costco"]),

    ("{brand} Ranch Dressing", "condiments", "condiments.dressing", "ranch-dressing.jpg", 399,
     "2 tbsp (30g)", 130, 14, 2, 0, 1, 260,
     "Vegetable oil (soybean and/or canola), water, egg yolk, sugar, salt, cultured nonfat buttermilk, natural flavors (soy), spices, dried garlic, dried onion, vinegar, phosphoric acid, xanthan gum, modified food starch, MSG, disodium phosphate.", "eggs,milk,soy", "",
     {"default": "16 fl oz"},
     ["heb","kroger","walmart","target","aldi","fiesta","costco","sams"]),

    # === DELI ===
    ("{brand} Oven-Roasted Turkey Breast Deli Sliced", "deli", "deli.meat", "turkey-breast.jpg", 549,
     "2 oz (56g)", 50, 0.5, 2, 9, 2, 530,
     "Turkey breast, water, contains 2% or less of modified food starch, dextrose, salt, potassium lactate, carrageenan, sodium phosphate, sodium diacetate, sodium ascorbate (vitamin C), sodium nitrite, smoke flavoring.", "", "",
     {"default": "16 oz"},
     ["heb","kroger","walmart","target","costco","sams","aldi","fiesta"]),

    ("{brand} Seasoned Rotisserie Chicken", "deli", "deli.prepared", "chicken-breast.jpg", 699,
     "3 oz (85g)", 140, 7, 1, 19, 0, 460,
     "Whole chicken, water, seasoning (salt, spices, garlic powder, onion powder, paprika), sodium phosphate.", "", "",
     {"default": "each (~32 oz)"},
     ["heb","kroger","walmart","target","costco","sams","wholefoods","fiesta"]),

    ("{brand} Sliced Provolone Cheese", "deli", "deli.cheese", "gruyere.jpg", 449,
     "1 slice (21g)", 70, 5, 0, 5, 0, 140,
     "Provolone cheese (pasteurized milk, cheese culture, salt, enzymes).", "milk", "",
     {"default": "8 oz"},
     ["heb","kroger","walmart","target","wholefoods","sprouts","aldi","fiesta"]),
]

def psql(sql):
    r = subprocess.run(["sudo","-u","postgres","psql","-d","hackthecart","-t","-A","-c",sql],
                       capture_output=True, text=True, timeout=10)
    out = r.stdout.strip()
    # Extract just the ID from "INSERT 0 1\nNN" type output
    lines = [l.strip() for l in out.split('\n') if l.strip()]
    return lines[-1] if lines else ""

def main():
    random.seed(42)
    print(f"Seeding {len(PRODUCTS)} product templates across {len(STORES)} stores...")

    # Clean old data
    psql("TRUNCATE price_observation, product_nutrition, product_ingredients, snap_eligibility, equivalence_group, canonical_products RESTART IDENTITY CASCADE")

    meili_docs = []
    eq_groups = {}  # name -> {id, product_ids, ...}
    product_count = 0

    for tmpl_idx, tmpl in enumerate(PRODUCTS):
        (name_tmpl, cat, cat_path, img, base_price, serving, cal, fat, carb, protein,
         sugar, sodium, ingredients, allergens_csv, tags_csv, sizes, store_list) = tmpl

        stores_for_product = store_list if store_list else list(STORES.keys())
        allergens = [a for a in allergens_csv.split(',') if a]
        tags = [t for t in tags_csv.split(',') if t]

        # Track prices across stores for the equivalence group
        store_prices = []

        for store_id in stores_for_product:
            store_name, store_brand, price_tier = STORES[store_id]

            # Product name: use store brand for store-brand items, generic for produce/meat
            if "{brand}" in name_tmpl:
                product_name = name_tmpl.replace("{brand}", store_brand)
            else:
                product_name = name_tmpl

            # Size for this store
            size = sizes.get(store_id, sizes.get("default", ""))

            # Price with store tier + random variance
            variance = random.uniform(-0.05, 0.05)
            price = max(29, int(base_price * price_tier * (1 + variance)))
            on_sale = random.random() < 0.12  # 12% chance

            image_url = f"{IMG}/{img}"
            esc = lambda s: s.replace("'", "''")

            # Insert product
            pid = psql(f"INSERT INTO canonical_products (name, brand, upc, category, size_unit, image_url) "
                       f"VALUES ('{esc(product_name)}', '{esc(store_brand)}', '', '{cat}', '{esc(size)}', '{image_url}') RETURNING id")
            if not pid or not pid.isdigit():
                print(f"  SKIP {product_name} @ {store_id} (pid={pid})")
                continue

            product_count += 1

            # Nutrition
            psql(f"INSERT INTO product_nutrition (canonical_product_id, serving_size_text, calories, total_fat_g, saturated_fat_g, sodium_mg, total_carbs_g, fiber_g, sugar_g, protein_g, source) "
                 f"VALUES ({pid}, '{esc(serving)}', {cal}, {fat}, {fat*0.35:.1f}, {sodium}, {carb}, {max(0,carb*0.08):.1f}, {sugar}, {protein}, 'seed')")

            # Ingredients
            a_arr = "ARRAY[" + ",".join(f"'{a}'" for a in allergens) + "]::text[]" if allergens else "'{}'::text[]"
            psql(f"INSERT INTO product_ingredients (canonical_product_id, ingredients_text, allergens, source) "
                 f"VALUES ({pid}, '{esc(ingredients)}', {a_arr}, 'seed')")

            # SNAP
            psql(f"INSERT INTO snap_eligibility (canonical_product_id, snap_eligible, wic_eligible) VALUES ({pid}, true, false)")

            # Price observation
            psql(f"INSERT INTO price_observation (store_id, canonical_id, price_cents, on_sale, observed_at) "
                 f"VALUES ('{store_id}', '{pid}', {price}, {str(on_sale).lower()}, NOW() - INTERVAL '{random.randint(0,72)} hours')")

            store_prices.append({
                "store_id": store_id,
                "store_name": store_name,
                "price_cents": price,
                "on_sale": on_sale,
            })

        # Create equivalence group for this product template
        generic_name = name_tmpl.replace("{brand} ", "")
        eg_id = f"eg-{tmpl_idx + 1}"
        # Get all product IDs for this template
        # (simplified: just use the template index)

        if store_prices:
            min_p = min(s["price_cents"] for s in store_prices)
            max_p = max(s["price_cents"] for s in store_prices)

            meili_docs.append({
                "id": eg_id,
                "equivalence_group_id": eg_id,
                "name": generic_name,
                "brand": "Multiple",
                "category_path": cat_path,
                "snap_eligible": True,
                "dietary_tags": tags,
                "image_url": f"{IMG}/{img}",
                "min_price_cents": min_p,
                "max_price_cents": max_p,
                "price_per_unit_cents": 0,
                "popularity_score": 50 + random.randint(0, 50),
                "trending_delta_7d": random.randint(-5, 10),
                "store_breakdown": store_prices,
            })

            cats = cat_path.split('.')
            cat_arr = "ARRAY[" + ",".join(f"'{c}'" for c in cats) + "]::text[]"
            psql(f"INSERT INTO equivalence_group (id, name, category_path, canonical_ids) "
                 f"VALUES ('{eg_id}', '{esc(generic_name)}', {cat_arr}, ARRAY[]::text[]) "
                 f"ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name")

        print(f"  [{tmpl_idx+1}/{len(PRODUCTS)}] {generic_name} -> {len(stores_for_product)} stores")

    # Push to Meilisearch
    print(f"\nPushing {len(meili_docs)} equivalence groups to Meilisearch...")
    data = json.dumps(meili_docs).encode()
    req = urllib.request.Request(
        f"{MEILI_URL}/indexes/products/documents?primaryKey=id",
        data=data,
        headers={"Authorization": f"Bearer {MEILI_KEY}", "Content-Type": "application/json"},
        method="PUT"
    )
    resp = urllib.request.urlopen(req)
    print(f"Meilisearch: {resp.status}")
    time.sleep(3)

    # Final stats
    print(f"\n=== FINAL STATS ===")
    print(f"Products inserted: {product_count}")
    print(f"Equivalence groups: {len(meili_docs)}")
    print(f"Products in DB: {psql('SELECT COUNT(*) FROM canonical_products')}")
    print(f"Nutrition records: {psql('SELECT COUNT(*) FROM product_nutrition')}")
    print(f"Ingredients records: {psql('SELECT COUNT(*) FROM product_ingredients')}")
    print(f"SNAP records: {psql('SELECT COUNT(*) FROM snap_eligibility')}")
    print(f"Price observations: {psql('SELECT COUNT(*) FROM price_observation')}")
    print(f"Equivalence groups: {psql('SELECT COUNT(*) FROM equivalence_group')}")

    req2 = urllib.request.Request(f"{MEILI_URL}/indexes/products/stats", headers={"Authorization": f"Bearer {MEILI_KEY}"})
    resp2 = urllib.request.urlopen(req2)
    stats = json.loads(resp2.read())
    print(f"Meilisearch documents: {stats['numberOfDocuments']}")
    print("\nDone!")

if __name__ == "__main__":
    main()
