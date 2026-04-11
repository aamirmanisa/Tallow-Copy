#!/usr/bin/env python3
"""Seed HackTheCart production with 94 grocery products.
Run on the Hetzner server: python3 seed_production.py
Populates: Postgres (canonical_products, product_nutrition, product_ingredients,
           equivalence_group, price_observation, snap_eligibility)
           + Meilisearch (products index)
"""
import json, subprocess, os, random, time

MEILI_KEY = os.environ.get("MEILI_KEY", "c299deec78c7b31d3d0db75b5aa25c5c")
MEILI_URL = "http://127.0.0.1:7700"
IMG = "https://img.spoonacular.com/ingredients_500x500"

STORES = [
    ("heb","H-E-B"),("kroger","Kroger"),("walmart","Walmart"),("target","Target"),
    ("aldi","Aldi"),("sams","Sam's Club"),("costco","Costco"),("wholefoods","Whole Foods"),
    ("sprouts","Sprouts"),("traderjoes","Trader Joe's"),("fiesta","Fiesta Mart"),
    ("hmart","H Mart"),("centralmarket","Central Market"),
]

# Product data: (name, brand, upc, category, category_path, size, image_file, snap, price_base,
#                serving, cal, fat, carb, protein, sugar, sodium, ingredients_text, allergens, dietary_tags)
PRODUCTS = [
    # DAIRY
    ("Whole Milk","H-E-B","041220070190","dairy","dairy.milk","1 gal","milk.jpg",True,389,"1 cup (240ml)",150,8,12,8,12,105,"Whole milk, vitamin D3.","milk",""),
    ("2% Reduced Fat Milk","Kroger","011110000033","dairy","dairy.milk","1 gal","milk.jpg",True,349,"1 cup (240ml)",120,5,12,8,12,120,"Reduced fat milk, vitamin A palmitate, vitamin D3.","milk",""),
    ("Organic Whole Milk","Horizon","742365003516","dairy","dairy.milk","64 fl oz","milk.jpg",True,599,"1 cup (240ml)",150,8,12,8,12,125,"Organic grade A milk, vitamin D3.","milk","organic"),
    ("Oat Milk Original","Oatly","757528008959","dairy","dairy.milk","64 fl oz","milk.jpg",True,499,"1 cup (240ml)",120,5,16,3,7,100,"Oat base (water, oats), rapeseed oil, calcium carbonate.","","vegan"),
    ("Almond Milk Unsweetened","Silk","025293001237","dairy","dairy.milk","64 fl oz","almond-milk.png",True,399,"1 cup (240ml)",30,2.5,1,1,0,170,"Almondmilk (filtered water, almonds), calcium carbonate.","tree nuts","vegan"),
    ("Large Eggs","Eggland's Best","027918000038","dairy","dairy.eggs","1 dozen","egg.jpg",True,399,"1 egg (50g)",70,4.5,0,6,0,65,"Fresh eggs.","eggs",""),
    ("Cage-Free Brown Eggs","Vital Farms","853046006000","dairy","dairy.eggs","1 dozen","egg.jpg",True,699,"1 egg (50g)",80,5,1,6,0,70,"Pasture-raised eggs.","eggs",""),
    ("Butter Unsalted","Kerrygold","767707000107","dairy","dairy.butter","8 oz","butter-sliced.jpg",True,499,"1 tbsp (14g)",100,11,0,0,0,0,"Pasteurized cream (from grass-fed cows).","milk",""),
    ("Greek Yogurt Plain Nonfat","Fage","689544400001","dairy","dairy.yogurt","32 oz","plain-yogurt.jpg",True,649,"1 cup (227g)",90,0,5,18,5,65,"Pasteurized skimmed milk, live active yogurt cultures.","milk",""),
    ("Shredded Mozzarella","Kraft","021000016242","dairy","dairy.cheese","8 oz","mozzarella.png",True,349,"0.25 cup (28g)",80,5,1,7,0,200,"Low-moisture part-skim mozzarella cheese.","milk",""),
    ("Heavy Whipping Cream","H-E-B","041220070305","dairy","dairy.cream","16 fl oz","milk.jpg",True,399,"1 tbsp (15ml)",50,5,0,0,0,5,"Heavy cream, polysorbate 80, carrageenan.","milk",""),
    ("Cream Cheese","Philadelphia","021000001316","dairy","dairy.cheese","8 oz","cream-cheese.jpg",True,349,"1 oz (28g)",90,9,1,2,1,100,"Pasteurized nonfat milk and milkfat, cheese culture, salt.","milk",""),
    ("Cottage Cheese 4%","Daisy","072157000109","dairy","dairy.cheese","24 oz","cottage-cheese.jpg",True,449,"0.5 cup (113g)",110,5,3,13,3,390,"Cultured pasteurized grade A skim milk, cream, salt.","milk",""),
    ("Sour Cream","Daisy","072157000802","dairy","dairy.cream","16 oz","sour-cream.jpg",True,299,"2 tbsp (30g)",60,5,1,1,1,15,"Grade A cultured cream.","milk",""),
    # PRODUCE
    ("Bananas","Del Monte","000000004011","produce","produce.fruit","1 lb","bananas.jpg",True,59,"1 medium (118g)",105,0.4,27,1.3,14,1,"Fresh bananas.","","vegan,gluten-free"),
    ("Organic Baby Spinach","Earthbound Farm","071430000229","produce","produce.leafy","5 oz","spinach.jpg",True,399,"3 cups (85g)",20,0,3,2,0,65,"Organic baby spinach.","","vegan,gluten-free,organic"),
    ("Avocados Hass","Fresh","000000004225","produce","produce.fruit","1 each","avocado.jpg",True,129,"1/3 medium (50g)",80,7,4,1,0.3,4,"Fresh Hass avocado.","","vegan,gluten-free"),
    ("Red Bell Pepper","Fresh","000000004688","produce","produce.vegetable","1 each","red-pepper.jpg",True,149,"1 medium (149g)",37,0.4,7,1.2,5,5,"Fresh red bell pepper.","","vegan,gluten-free"),
    ("Russet Potatoes","Fresh","000000004072","produce","produce.vegetable","5 lb bag","sweet-potato.jpg",True,399,"1 medium (148g)",110,0,26,3,1,8,"Fresh russet potatoes.","","vegan,gluten-free"),
    ("Yellow Onion","Fresh","000000004093","produce","produce.vegetable","1 each","white-onion.jpg",True,89,"1 medium (110g)",44,0.1,10,1.2,4.7,4,"Fresh yellow onion.","","vegan,gluten-free"),
    ("Garlic","Fresh","000000004608","produce","produce.vegetable","1 head","garlic.jpg",True,69,"3 cloves (9g)",13,0,3,0.6,0.1,2,"Fresh garlic.","","vegan,gluten-free"),
    ("Roma Tomatoes","Fresh","000000004087","produce","produce.vegetable","1 lb","roma-tomatoes.jpg",True,149,"1 medium (62g)",11,0.1,2.4,0.6,1.6,3,"Fresh Roma tomatoes.","","vegan,gluten-free"),
    ("Blueberries","Driscoll's","759669000325","produce","produce.fruit","6 oz","blueberries.jpg",True,349,"1 cup (148g)",84,0.5,21,1.1,15,1,"Fresh blueberries.","","vegan,gluten-free"),
    ("Strawberries","Driscoll's","759669000332","produce","produce.fruit","1 lb","strawberries.jpg",True,399,"8 medium (144g)",46,0.4,11,1,7,1,"Fresh strawberries.","","vegan,gluten-free"),
    ("Lemons","Sunkist","000000004053","produce","produce.fruit","1 each","lemons.jpg",True,59,"1 medium (58g)",17,0.2,5.4,0.6,1.5,1,"Fresh lemon.","","vegan,gluten-free"),
    ("Broccoli Crowns","Fresh","000000004060","produce","produce.vegetable","1 lb","broccoli.jpg",True,199,"1 cup chopped (91g)",31,0.3,6,2.6,1.5,30,"Fresh broccoli.","","vegan,gluten-free"),
    ("Carrots","Cal-Organic","033383002224","produce","produce.vegetable","2 lb bag","carrots.jpg",True,249,"1 medium (61g)",25,0.1,6,0.6,2.9,42,"Organic carrots.","","vegan,gluten-free,organic"),
    ("Celery","Fresh","000000004070","produce","produce.vegetable","1 bunch","celery.jpg",True,199,"2 stalks (110g)",15,0.2,3,0.7,1.4,80,"Fresh celery.","","vegan,gluten-free"),
    ("Sweet Potatoes","Fresh","000000004091","produce","produce.vegetable","1 lb","sweet-potato.jpg",True,129,"1 medium (130g)",103,0.1,24,2.3,7.4,41,"Fresh sweet potato.","","vegan,gluten-free"),
    # MEAT
    ("Boneless Skinless Chicken Breast","Tyson","023700012524","meat","meat.poultry","2.5 lb","chicken-breast.jpg",True,899,"4 oz (112g)",110,1,0,23,0,210,"Boneless skinless chicken breast with rib meat.","",""),
    ("Ground Beef 80/20","H-E-B","041220702596","meat","meat.beef","1 lb","ground-beef.jpg",True,549,"4 oz (112g)",280,23,0,17,0,75,"Ground beef.","",""),
    ("Ground Turkey 93/7","Jennie-O","842234001020","meat","meat.poultry","1 lb","turkey-breast.jpg",True,499,"4 oz (112g)",160,8,0,22,0,90,"Ground turkey.","",""),
    ("Atlantic Salmon Fillet","Fresh","000000002044","meat","meat.seafood","1 lb","salmon.jpg",True,999,"4 oz (112g)",208,13,0,20,0,59,"Fresh Atlantic salmon.","fish",""),
    ("Pork Tenderloin","Smithfield","070800201501","meat","meat.pork","1.5 lb","pork-loin.jpg",True,649,"4 oz (112g)",120,3,0,22,0,48,"Pork tenderloin.","",""),
    ("Bacon Hickory Smoked","Oscar Mayer","044700003503","meat","meat.pork","16 oz","bacon.jpg",True,699,"2 slices (17g)",80,7,0,4,0,260,"Cured with water, salt, sugar, sodium phosphate.","",""),
    ("Italian Sausage Links","Johnsonville","077900000120","meat","meat.pork","19 oz","italian-sausage.jpg",True,549,"1 link (84g)",260,22,2,14,2,700,"Pork, water, corn syrup, seasoning.","",""),
    ("Shrimp Raw 21-25ct","SeaPak","077900001233","meat","meat.seafood","1 lb","shrimp.jpg",True,899,"4 oz (112g)",120,2,1,23,0,170,"Shrimp, salt, sodium tripolyphosphate.","shellfish",""),
    # BAKERY
    ("Honey Wheat Bread","Nature's Own","072220000127","bakery","bakery.bread","20 oz","whole-wheat-bread.jpg",True,369,"1 slice (26g)",60,1,12,3,2,110,"Unbleached enriched flour, water, honey, wheat gluten.","wheat,milk,soy",""),
    ("Sourdough Bread","SF Baking Co.","072250045315","bakery","bakery.bread","24 oz","whole-wheat-bread.jpg",True,449,"1 slice (32g)",80,0,16,3,0,150,"Unbleached enriched wheat flour, water, salt, yeast.","wheat",""),
    ("Everything Bagels","Thomas'","048121161614","bakery","bakery.bread","6 ct","bagels.jpg",True,449,"1 bagel (95g)",260,2,52,10,6,450,"Enriched wheat flour, water, sugar, sesame seeds.","wheat,sesame",""),
    ("Corn Tortillas","Mission","073731071038","bakery","bakery.tortillas","30 ct","corn-tortillas.jpg",True,299,"2 tortillas (52g)",100,1,22,2,0,10,"Ground corn treated with lime, water.","",""),
    ("Flour Tortillas","Mission","073731071021","bakery","bakery.tortillas","10 ct","flour-tortillas.jpg",True,349,"1 tortilla (44g)",140,3.5,23,3,1,360,"Enriched bleached wheat flour, water.","wheat",""),
    ("Hamburger Buns","Ball Park","045000117501","bakery","bakery.bread","8 ct","hot-dog-buns.jpg",True,299,"1 bun (43g)",120,2,22,4,3,200,"Enriched wheat flour, water, high fructose corn syrup.","wheat,soy",""),
    # PANTRY
    ("Peanut Butter Creamy","Jif","051500006023","pantry","pantry.spreads","16 oz","peanut-butter.jpg",True,399,"2 tbsp (33g)",190,16,8,7,3,140,"Roasted peanuts, sugar, molasses.","peanuts",""),
    ("Pasta Spaghetti","Barilla","076808501605","pantry","pantry.pasta","16 oz","spaghetti.jpg",True,179,"2 oz dry (56g)",200,1,42,7,2,0,"Semolina (wheat), durum wheat flour.","wheat",""),
    ("Marinara Sauce","Rao's","070149000000","pantry","pantry.sauce","24 oz","tomato-paste.jpg",True,799,"0.5 cup (125g)",80,5,4,1,3,380,"Italian whole peeled tomatoes, olive oil, fresh onions.","",""),
    ("Black Beans","Bush's","039400016830","pantry","pantry.canned","15 oz","black-beans.jpg",True,129,"0.5 cup (130g)",110,0,20,7,0,380,"Prepared black beans, water, salt.","","vegan,gluten-free"),
    ("Diced Tomatoes","Muir Glen","725342460618","pantry","pantry.canned","14.5 oz","tomato.jpg",True,219,"0.5 cup (121g)",30,0,6,1,3,290,"Organic tomatoes, organic tomato juice, sea salt.","","vegan,gluten-free,organic"),
    ("Chicken Broth Low Sodium","Swanson","051000143655","pantry","pantry.broth","32 oz","chicken-broth.png",True,299,"1 cup (240ml)",10,0.5,1,1,1,440,"Chicken stock, salt, natural flavoring.","","gluten-free"),
    ("Extra Virgin Olive Oil","Bertolli","036200017201","pantry","pantry.oil","17 fl oz","olive-oil.jpg",True,799,"1 tbsp (15ml)",120,14,0,0,0,0,"Extra virgin olive oil.","","vegan,gluten-free"),
    ("Jasmine Rice","Mahatma","017400103022","pantry","pantry.grain","2 lb","rice.jpg",True,349,"0.25 cup dry (45g)",160,0,36,3,0,0,"Enriched long grain rice.","","vegan,gluten-free"),
    ("Honey","Nature Nate's","038778830001","pantry","pantry.sweetener","16 oz","honey.jpg",True,899,"1 tbsp (21g)",60,0,17,0,17,0,"100% pure, raw and unfiltered honey.","","gluten-free"),
    ("All-Purpose Flour","King Arthur","071012010004","pantry","pantry.baking","5 lb","flour.jpg",True,499,"0.25 cup (30g)",110,0,23,4,0,0,"Unbleached hard red wheat flour, malted barley flour.","wheat",""),
    ("Granulated Sugar","Domino","049200026199","pantry","pantry.baking","4 lb","white-sugar.jpg",True,399,"1 tsp (4g)",15,0,4,0,4,0,"Cane sugar.","","vegan,gluten-free"),
    ("Canola Oil","Wesson","027000600009","pantry","pantry.oil","48 fl oz","vegetable-oil.jpg",True,499,"1 tbsp (14g)",120,14,0,0,0,0,"Canola oil.","","vegan,gluten-free"),
    ("Apple Cider Vinegar","Bragg","074305001321","pantry","pantry.vinegar","16 fl oz","apple-cider-vinegar.jpg",True,499,"1 tbsp (15ml)",0,0,0,0,0,0,"Certified organic raw apple cider vinegar.","","vegan,gluten-free,organic"),
    ("Soy Sauce","Kikkoman","041390000195","pantry","pantry.condiment","10 fl oz","soy-sauce.jpg",True,299,"1 tbsp (15ml)",10,0,1,1,0,920,"Water, wheat, soybeans, salt.","wheat,soy",""),
    # SNACKS
    ("Goldfish Cheddar","Pepperidge Farm","014100088325","snacks","snacks.crackers","6.6 oz","crackers.jpg",True,299,"55 pieces (30g)",140,5,20,4,1,250,"Enriched wheat flour, cheddar cheese, vegetable oils.","wheat,milk",""),
    ("Lay's Classic Potato Chips","Frito-Lay","028400017602","snacks","snacks.chips","8 oz","potato-chips.jpg",True,449,"15 chips (28g)",160,10,15,2,1,170,"Potatoes, vegetable oil, salt.","",""),
    ("Oreos Original","Nabisco","044000030438","snacks","snacks.cookies","14.3 oz","crackers.jpg",True,449,"3 cookies (34g)",160,7,25,1,14,135,"Enriched flour, sugar, palm oil, cocoa.","wheat,soy",""),
    ("Trail Mix Classic","Great Value","078742099019","snacks","snacks.nuts","26 oz","almonds.jpg",True,699,"3 tbsp (30g)",150,9,13,5,8,35,"Peanuts, raisins, milk chocolate candies.","peanuts,milk,soy,tree nuts",""),
    ("Hummus Classic","Sabra","040822011150","snacks","snacks.dip","10 oz","hummus.jpg",True,449,"2 tbsp (28g)",70,5,4,2,0,130,"Chickpeas, tahini, soybean oil, garlic, salt.","sesame",""),
    # BEVERAGES
    ("Orange Juice No Pulp","Tropicana","048500202203","beverages","beverages.juice","52 fl oz","orange-juice.jpg",True,499,"8 fl oz (240ml)",110,0,26,2,22,0,"100% orange juice.","","gluten-free"),
    ("Sparkling Water Lime","Topo Chico","021136182002","beverages","beverages.water","12 oz","water.jpg",True,149,"12 fl oz (355ml)",0,0,0,0,0,35,"Carbonated mineral water, natural flavors.","","vegan,gluten-free"),
    ("Coffee Medium Roast","Folgers","025500001302","beverages","beverages.coffee","30.5 oz","coffee-beans.jpg",True,999,"6 fl oz brewed",0,0,0,0,0,0,"100% pure coffee.","","vegan,gluten-free"),
    ("Apple Juice","Mott's","014800001105","beverages","beverages.juice","64 fl oz","apple-juice.jpg",True,349,"8 fl oz (240ml)",120,0,28,0,28,15,"Apple juice from concentrate, ascorbic acid.","","gluten-free"),
    # FROZEN
    ("Vanilla Ice Cream","Blue Bell","071899101000","frozen","frozen.dessert","0.5 gal","vanilla-ice-cream.jpg",True,599,"2/3 cup (98g)",210,11,24,4,20,80,"Milk, cream, sugar, skim milk, egg yolks, vanilla.","milk,eggs",""),
    ("Frozen Mixed Vegetables","Birds Eye","014500016300","frozen","frozen.vegetables","16 oz","peas.jpg",True,199,"2/3 cup (85g)",50,0,9,2,2,25,"Corn, green beans, peas, carrots, lima beans.","","vegan,gluten-free"),
    ("Chicken Nuggets","Tyson","023700012685","frozen","frozen.prepared","32 oz","chicken-nuggets.jpg",True,899,"5 nuggets (89g)",240,15,14,12,0,480,"Chicken, water, wheat flour, corn starch.","wheat",""),
    ("French Fries Crinkle Cut","Ore-Ida","013120001058","frozen","frozen.potatoes","32 oz","peas.jpg",True,449,"15 fries (84g)",120,3.5,20,2,0,270,"Potatoes, vegetable oil, salt.","","vegan"),
    ("Frozen Pizza Pepperoni","DiGiorno","071921022075","frozen","frozen.prepared","27.5 oz","spaghetti.jpg",True,699,"1/6 pizza (139g)",310,13,36,13,6,750,"Enriched flour, mozzarella cheese, pepperoni.","wheat,milk,soy",""),
    # CEREAL
    ("Honey Nut Cheerios","General Mills","016000275263","cereal","cereal.cold","10.8 oz","cheerios.jpg",True,449,"1 cup (28g)",110,1.5,22,2,9,190,"Whole grain oats, sugar, oat bran, honey.","wheat",""),
    ("Quaker Old Fashioned Oats","Quaker","030000010006","cereal","cereal.hot","18 oz","rolled-oats.jpg",True,399,"0.5 cup dry (40g)",150,3,27,5,1,0,"100% whole grain rolled oats.","",""),
    ("Frosted Flakes","Kellogg's","038000001390","cereal","cereal.cold","13.5 oz","cheerios.jpg",True,449,"3/4 cup (29g)",110,0,27,1,12,150,"Milled corn, sugar, malt flavor, salt.","",""),
    ("Pancake Mix Buttermilk","Krusteaz","041449102054","cereal","cereal.hot","2 lb","pancake-syrup.jpg",True,349,"1/3 cup dry (42g)",150,2,30,4,6,440,"Enriched bleached flour, sugar, buttermilk.","wheat,milk,eggs,soy",""),
    ("Maple Syrup Pure","Kirkland","096619270057","cereal","cereal.topping","33.8 fl oz","maple-syrup.png",True,1299,"1/4 cup (60ml)",210,0,53,0,48,5,"Organic maple syrup.","",""),
    # CONDIMENTS
    ("Ketchup","Heinz","013000001243","condiments","condiments.sauce","20 oz","ketchup.jpg",True,349,"1 tbsp (17g)",20,0,5,0,4,160,"Tomato concentrate, distilled vinegar, high fructose corn syrup.","",""),
    ("Yellow Mustard","French's","041500002330","condiments","condiments.sauce","14 oz","mustard.jpg",True,199,"1 tsp (5g)",0,0,0,0,0,55,"Distilled vinegar, water, mustard seed, salt, turmeric.","",""),
    ("Mayonnaise","Hellmann's","048001213562","condiments","condiments.sauce","30 fl oz","mayonnaise.jpg",True,549,"1 tbsp (13g)",90,10,0,0,0,90,"Soybean oil, water, whole eggs, vinegar, salt.","eggs,soy",""),
    ("Sriracha Hot Sauce","Huy Fong","024463061095","condiments","condiments.sauce","17 oz","tabasco.jpg",True,399,"1 tsp (5g)",5,0,1,0,1,80,"Chili, sugar, salt, garlic, distilled vinegar.","",""),
    ("Italian Seasoning","McCormick","052100073279","condiments","condiments.spice","0.75 oz","garlic-powder.jpg",True,399,"0.25 tsp",0,0,0,0,0,0,"Marjoram, thyme, rosemary, savory, sage, oregano, basil.","",""),
    ("Taco Seasoning","Old El Paso","046000814018","condiments","condiments.spice","1 oz","garlic-powder.jpg",True,129,"2 tsp (6g)",15,0,3,0,1,310,"Spices, chili pepper, cumin, garlic, paprika, salt.","",""),
    ("Ranch Dressing","Hidden Valley","071100003413","condiments","condiments.dressing","16 fl oz","ranch-dressing.jpg",True,449,"2 tbsp (30g)",130,14,2,0,1,260,"Vegetable oil, water, egg yolk, sugar, salt.","eggs,milk,soy",""),
    # DELI
    ("Sliced Turkey Breast","Oscar Mayer","044700028520","deli","deli.meat","16 oz","turkey-breast.jpg",True,549,"2 oz (56g)",50,0.5,2,9,2,530,"Turkey breast, water, modified food starch, salt.","",""),
    ("Rotisserie Chicken","H-E-B","041220955701","deli","deli.prepared","1 each","chicken-breast.jpg",True,699,"3 oz (85g)",140,7,1,19,0,460,"Chicken, water, seasoning, salt, spices.","",""),
    ("Sliced Provolone","Sargento","046100000427","deli","deli.cheese","8 oz","gruyere.jpg",True,449,"1 slice (21g)",70,5,0,5,0,140,"Provolone cheese (pasteurized milk, cheese culture, salt).","milk",""),
]

random.seed(42)

def run_sql(sql):
    subprocess.run(["sudo","-u","postgres","psql","-d","hackthecart","-c",sql], capture_output=True)

def main():
    print(f"Seeding {len(PRODUCTS)} products...")

    # Clear old data
    run_sql("DELETE FROM price_observation WHERE canonical_id::int > 0")
    run_sql("DELETE FROM product_nutrition")
    run_sql("DELETE FROM product_ingredients")
    run_sql("DELETE FROM snap_eligibility")
    run_sql("DELETE FROM equivalence_group")
    run_sql("DELETE FROM canonical_products")

    meili_docs = []

    for i, p in enumerate(PRODUCTS):
        pid = str(i + 1)
        name, brand, upc, cat, cat_path, size, img_file, snap, base_price = p[:9]
        serving, cal, fat, carb, protein, sugar, sodium = p[9:16]
        ingredients_text, allergens, dietary_tags = p[16:19]

        image_url = f"{IMG}/{img_file}"

        # Insert canonical_products
        run_sql(f"""INSERT INTO canonical_products (id, name, brand, upc, category, size_value, image_url)
                    VALUES ({pid}, '{name.replace("'","''")}', '{brand.replace("'","''")}', '{upc}', '{cat}', '{size.replace("'","''")}', '{image_url}')
                    ON CONFLICT (id) DO UPDATE SET name=EXCLUDED.name, brand=EXCLUDED.brand, image_url=EXCLUDED.image_url""")

        # Insert product_nutrition
        run_sql(f"""INSERT INTO product_nutrition (canonical_product_id, serving_size, calories, total_fat_g, saturated_fat_g,
                    sodium_mg, total_carbs_g, dietary_fiber_g, total_sugars_g, protein_g)
                    VALUES ({pid}, '{serving}', {cal}, {fat}, {fat*0.35:.1f}, {sodium}, {carb}, {carb*0.1:.1f}, {sugar}, {protein})
                    ON CONFLICT (canonical_product_id) DO UPDATE SET calories=EXCLUDED.calories, protein_g=EXCLUDED.protein_g""")

        # Insert product_ingredients
        allergen_list = '{' + ','.join(f'"{a}"' for a in allergens.split(',') if a) + '}'
        diet_list = '{' + ','.join(f'"{t}"' for t in dietary_tags.split(',') if t) + '}'
        run_sql(f"""INSERT INTO product_ingredients (canonical_product_id, ingredients_text, allergens, dietary_flags)
                    VALUES ({pid}, '{ingredients_text.replace("'","''")}', '{allergen_list}', '{diet_list}')
                    ON CONFLICT (canonical_product_id) DO UPDATE SET ingredients_text=EXCLUDED.ingredients_text""")

        # Insert snap_eligibility
        run_sql(f"""INSERT INTO snap_eligibility (canonical_product_id, snap_eligible, wic_eligible)
                    VALUES ({pid}, {str(snap).lower()}, false)
                    ON CONFLICT (canonical_product_id) DO UPDATE SET snap_eligible=EXCLUDED.snap_eligible""")

        # Insert price_observations for each store (13 stores)
        for j, (store_id, store_name) in enumerate(STORES):
            variance = ((i * 7 + j * 13) % 30) - 15  # -15% to +14%
            price = max(29, int(base_price * (1 + variance / 100)))
            on_sale = (i + j) % 8 == 0
            run_sql(f"""INSERT INTO price_observation (store_id, canonical_id, price_cents, on_sale, observed_at)
                        VALUES ('{store_id}', '{pid}', {price}, {str(on_sale).lower()}, NOW() - INTERVAL '{j} hours')""")

        # Build Meilisearch document
        prices = []
        for j, (sid, sname) in enumerate(STORES):
            variance = ((i * 7 + j * 13) % 30) - 15
            prices.append(max(29, int(base_price * (1 + variance / 100))))

        meili_docs.append({
            "id": pid,
            "equivalence_group_id": pid,
            "name": name,
            "brand": brand,
            "category_path": cat_path,
            "snap_eligible": snap,
            "dietary_tags": [t for t in dietary_tags.split(',') if t],
            "image_url": image_url,
            "min_price_cents": min(prices),
            "max_price_cents": max(prices),
            "price_per_unit_cents": 0,
            "popularity_score": 50 + random.randint(0, 50),
            "trending_delta_7d": random.randint(-5, 10),
            "store_breakdown": [
                {"store_id": sid, "store_name": sname, "price_cents": max(29, int(base_price * (1 + ((i*7+j*13)%30-15)/100))), "on_sale": (i+j)%8==0}
                for j, (sid, sname) in enumerate(STORES)
            ],
        })

    # Insert equivalence groups
    for i, p in enumerate(PRODUCTS):
        pid = str(i + 1)
        name = p[0]
        cat_path = p[4].split('.')
        run_sql(f"""INSERT INTO equivalence_group (id, name, category_path, canonical_ids)
                    VALUES ('{pid}', '{name.replace("'","''")}', ARRAY{cat_path}, ARRAY['{pid}'])
                    ON CONFLICT (id) DO UPDATE SET name=EXCLUDED.name""")

    # Push to Meilisearch
    print(f"Pushing {len(meili_docs)} documents to Meilisearch...")
    import urllib.request
    req = urllib.request.Request(
        f"{MEILI_URL}/indexes/products/documents?primaryKey=id",
        data=json.dumps(meili_docs).encode(),
        headers={"Authorization": f"Bearer {MEILI_KEY}", "Content-Type": "application/json"},
        method="PUT"
    )
    resp = urllib.request.urlopen(req)
    print(f"Meilisearch response: {resp.status} {resp.read().decode()[:200]}")

    print("Done! Verifying...")
    # Quick verification
    import time
    time.sleep(2)
    req2 = urllib.request.Request(
        f"{MEILI_URL}/indexes/products/stats",
        headers={"Authorization": f"Bearer {MEILI_KEY}"}
    )
    resp2 = urllib.request.urlopen(req2)
    print(f"Meilisearch stats: {resp2.read().decode()[:200]}")

if __name__ == "__main__":
    main()
