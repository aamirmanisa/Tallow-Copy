#!/usr/bin/env python3
"""Seed HackTheCart production v2 — fixed for actual schema."""
import json, subprocess, os, random, time, urllib.request

MEILI_KEY = "c299deec78c7b31d3d0db75b5aa25c5c"
MEILI_URL = "http://127.0.0.1:7700"
IMG = "https://img.spoonacular.com/ingredients_500x500"

STORES = [
    ("heb","H-E-B"),("kroger","Kroger"),("walmart","Walmart"),("target","Target"),
    ("aldi","Aldi"),("sams","Sam's Club"),("costco","Costco"),("wholefoods","Whole Foods"),
    ("sprouts","Sprouts"),("traderjoes","Trader Joe's"),("fiesta","Fiesta Mart"),
    ("hmart","H Mart"),("centralmarket","Central Market"),
]

# (name, brand, upc, cat, cat_path, img, snap, base_price, serving, cal, fat, carb, protein, sugar, sodium, ingredients, allergens_csv, tags_csv)
P = [
    ("Whole Milk","H-E-B","041220070190","dairy","dairy.milk","milk.jpg",True,389,"1 cup",150,8,12,8,12,105,"Whole milk, vitamin D3.","milk",""),
    ("2% Reduced Fat Milk","Kroger","011110000033","dairy","dairy.milk","milk.jpg",True,349,"1 cup",120,5,12,8,12,120,"Reduced fat milk, vitamin A palmitate, vitamin D3.","milk",""),
    ("Organic Whole Milk","Horizon","742365003516","dairy","dairy.milk","milk.jpg",True,599,"1 cup",150,8,12,8,12,125,"Organic grade A milk, vitamin D3.","milk","organic"),
    ("Oat Milk Original","Oatly","757528008959","dairy","dairy.milk","milk.jpg",True,499,"1 cup",120,5,16,3,7,100,"Oat base (water, oats), rapeseed oil, calcium carbonate.","","vegan"),
    ("Almond Milk Unsweetened","Silk","025293001237","dairy","dairy.milk","almond-milk.png",True,399,"1 cup",30,2.5,1,1,0,170,"Almondmilk (filtered water, almonds), calcium carbonate.","tree nuts","vegan"),
    ("Large Eggs","Eggland's Best","027918000038","dairy","dairy.eggs","egg.jpg",True,399,"1 egg",70,4.5,0,6,0,65,"Fresh eggs.","eggs",""),
    ("Cage-Free Brown Eggs","Vital Farms","853046006000","dairy","dairy.eggs","egg.jpg",True,699,"1 egg",80,5,1,6,0,70,"Pasture-raised eggs.","eggs",""),
    ("Butter Unsalted","Kerrygold","767707000107","dairy","dairy.butter","butter-sliced.jpg",True,499,"1 tbsp",100,11,0,0,0,0,"Pasteurized cream from grass-fed cows.","milk",""),
    ("Greek Yogurt Nonfat","Fage","689544400001","dairy","dairy.yogurt","plain-yogurt.jpg",True,649,"1 cup",90,0,5,18,5,65,"Pasteurized skimmed milk, live active cultures.","milk",""),
    ("Shredded Mozzarella","Kraft","021000016242","dairy","dairy.cheese","mozzarella.png",True,349,"0.25 cup",80,5,1,7,0,200,"Low-moisture part-skim mozzarella cheese.","milk",""),
    ("Cream Cheese","Philadelphia","021000001316","dairy","dairy.cheese","cream-cheese.jpg",True,349,"1 oz",90,9,1,2,1,100,"Pasteurized nonfat milk and milkfat, cheese culture.","milk",""),
    ("Bananas","Del Monte","000000004011","produce","produce.fruit","bananas.jpg",True,59,"1 medium",105,0.4,27,1.3,14,1,"Fresh bananas.","","vegan,gluten-free"),
    ("Organic Baby Spinach","Earthbound","071430000229","produce","produce.leafy","spinach.jpg",True,399,"3 cups",20,0,3,2,0,65,"Organic baby spinach.","","vegan,gluten-free,organic"),
    ("Avocados Hass","Fresh","000000004225","produce","produce.fruit","avocado.jpg",True,129,"1/3 medium",80,7,4,1,0.3,4,"Fresh Hass avocado.","","vegan,gluten-free"),
    ("Red Bell Pepper","Fresh","000000004688","produce","produce.vegetable","red-pepper.jpg",True,149,"1 medium",37,0.4,7,1.2,5,5,"Fresh red bell pepper.","","vegan,gluten-free"),
    ("Russet Potatoes 5lb","Fresh","000000004072","produce","produce.vegetable","sweet-potato.jpg",True,399,"1 medium",110,0,26,3,1,8,"Fresh russet potatoes.","","vegan,gluten-free"),
    ("Yellow Onion","Fresh","000000004093","produce","produce.vegetable","white-onion.jpg",True,89,"1 medium",44,0.1,10,1.2,4.7,4,"Fresh yellow onion.","","vegan,gluten-free"),
    ("Garlic","Fresh","000000004608","produce","produce.vegetable","garlic.jpg",True,69,"3 cloves",13,0,3,0.6,0.1,2,"Fresh garlic.","","vegan,gluten-free"),
    ("Roma Tomatoes","Fresh","000000004087","produce","produce.vegetable","roma-tomatoes.jpg",True,149,"1 medium",11,0.1,2.4,0.6,1.6,3,"Fresh Roma tomatoes.","","vegan,gluten-free"),
    ("Blueberries","Driscoll's","759669000325","produce","produce.fruit","blueberries.jpg",True,349,"1 cup",84,0.5,21,1.1,15,1,"Fresh blueberries.","","vegan,gluten-free"),
    ("Strawberries","Driscoll's","759669000332","produce","produce.fruit","strawberries.jpg",True,399,"8 medium",46,0.4,11,1,7,1,"Fresh strawberries.","","vegan,gluten-free"),
    ("Broccoli Crowns","Fresh","000000004060","produce","produce.vegetable","broccoli.jpg",True,199,"1 cup",31,0.3,6,2.6,1.5,30,"Fresh broccoli.","","vegan,gluten-free"),
    ("Carrots 2lb","Cal-Organic","033383002224","produce","produce.vegetable","carrots.jpg",True,249,"1 medium",25,0.1,6,0.6,2.9,42,"Organic carrots.","","vegan,gluten-free,organic"),
    ("Sweet Potatoes","Fresh","000000004091","produce","produce.vegetable","sweet-potato.jpg",True,129,"1 medium",103,0.1,24,2.3,7.4,41,"Fresh sweet potato.","","vegan,gluten-free"),
    ("Chicken Breast Boneless","Tyson","023700012524","meat","meat.poultry","chicken-breast.jpg",True,899,"4 oz",110,1,0,23,0,210,"Boneless skinless chicken breast with rib meat.","",""),
    ("Ground Beef 80/20","H-E-B","041220702596","meat","meat.beef","ground-beef.jpg",True,549,"4 oz",280,23,0,17,0,75,"Ground beef.","",""),
    ("Ground Turkey 93/7","Jennie-O","842234001020","meat","meat.poultry","turkey-breast.jpg",True,499,"4 oz",160,8,0,22,0,90,"Ground turkey.","",""),
    ("Atlantic Salmon Fillet","Fresh","000000002044","meat","meat.seafood","salmon.jpg",True,999,"4 oz",208,13,0,20,0,59,"Fresh Atlantic salmon.","fish",""),
    ("Bacon Hickory Smoked","Oscar Mayer","044700003503","meat","meat.pork","bacon.jpg",True,699,"2 slices",80,7,0,4,0,260,"Cured with water, salt, sugar, sodium phosphate.","",""),
    ("Shrimp Raw 21-25ct","SeaPak","077900001233","meat","meat.seafood","shrimp.jpg",True,899,"4 oz",120,2,1,23,0,170,"Shrimp, salt, sodium tripolyphosphate.","shellfish",""),
    ("Honey Wheat Bread","Nature's Own","072220000127","bakery","bakery.bread","whole-wheat-bread.jpg",True,369,"1 slice",60,1,12,3,2,110,"Enriched flour, water, honey, wheat gluten.","wheat,milk,soy",""),
    ("Corn Tortillas 30ct","Mission","073731071038","bakery","bakery.tortillas","corn-tortillas.jpg",True,299,"2 tortillas",100,1,22,2,0,10,"Ground corn treated with lime, water.","",""),
    ("Flour Tortillas 10ct","Mission","073731071021","bakery","bakery.tortillas","flour-tortillas.jpg",True,349,"1 tortilla",140,3.5,23,3,1,360,"Enriched bleached wheat flour, water.","wheat",""),
    ("Peanut Butter Creamy","Jif","051500006023","pantry","pantry.spreads","peanut-butter.jpg",True,399,"2 tbsp",190,16,8,7,3,140,"Roasted peanuts, sugar, molasses.","peanuts",""),
    ("Pasta Spaghetti","Barilla","076808501605","pantry","pantry.pasta","spaghetti.jpg",True,179,"2 oz dry",200,1,42,7,2,0,"Semolina (wheat), durum wheat flour.","wheat",""),
    ("Marinara Sauce","Rao's","070149000000","pantry","pantry.sauce","tomato-paste.jpg",True,799,"0.5 cup",80,5,4,1,3,380,"Italian whole peeled tomatoes, olive oil, onions.","",""),
    ("Black Beans","Bush's","039400016830","pantry","pantry.canned","black-beans.jpg",True,129,"0.5 cup",110,0,20,7,0,380,"Prepared black beans, water, salt.","","vegan,gluten-free"),
    ("Olive Oil Extra Virgin","Bertolli","036200017201","pantry","pantry.oil","olive-oil.jpg",True,799,"1 tbsp",120,14,0,0,0,0,"Extra virgin olive oil.","","vegan,gluten-free"),
    ("Jasmine Rice 2lb","Mahatma","017400103022","pantry","pantry.grain","rice.jpg",True,349,"0.25 cup",160,0,36,3,0,0,"Enriched long grain rice.","","vegan,gluten-free"),
    ("Honey Raw","Nature Nate's","038778830001","pantry","pantry.sweetener","honey.jpg",True,899,"1 tbsp",60,0,17,0,17,0,"100% pure raw unfiltered honey.","","gluten-free"),
    ("All-Purpose Flour 5lb","King Arthur","071012010004","pantry","pantry.baking","flour.jpg",True,499,"0.25 cup",110,0,23,4,0,0,"Unbleached hard red wheat flour.","wheat",""),
    ("Soy Sauce","Kikkoman","041390000195","pantry","pantry.condiment","soy-sauce.jpg",True,299,"1 tbsp",10,0,1,1,0,920,"Water, wheat, soybeans, salt.","wheat,soy",""),
    ("Lay's Classic Chips","Frito-Lay","028400017602","snacks","snacks.chips","potato-chips.jpg",True,449,"15 chips",160,10,15,2,1,170,"Potatoes, vegetable oil, salt.","",""),
    ("Trail Mix Classic","Great Value","078742099019","snacks","snacks.nuts","almonds.jpg",True,699,"3 tbsp",150,9,13,5,8,35,"Peanuts, raisins, milk chocolate candies.","peanuts,milk,soy,tree nuts",""),
    ("Hummus Classic","Sabra","040822011150","snacks","snacks.dip","hummus.jpg",True,449,"2 tbsp",70,5,4,2,0,130,"Chickpeas, tahini, soybean oil, garlic, salt.","sesame",""),
    ("Orange Juice","Tropicana","048500202203","beverages","beverages.juice","orange-juice.jpg",True,499,"8 fl oz",110,0,26,2,22,0,"100% orange juice.","","gluten-free"),
    ("Coffee Medium Roast","Folgers","025500001302","beverages","beverages.coffee","coffee-beans.jpg",True,999,"6 fl oz",0,0,0,0,0,0,"100% pure coffee.","","vegan,gluten-free"),
    ("Vanilla Ice Cream","Blue Bell","071899101000","frozen","frozen.dessert","vanilla-ice-cream.jpg",True,599,"2/3 cup",210,11,24,4,20,80,"Milk, cream, sugar, egg yolks, vanilla.","milk,eggs",""),
    ("Frozen Mixed Vegetables","Birds Eye","014500016300","frozen","frozen.vegetables","peas.jpg",True,199,"2/3 cup",50,0,9,2,2,25,"Corn, green beans, peas, carrots.","","vegan,gluten-free"),
    ("Chicken Nuggets 32oz","Tyson","023700012685","frozen","frozen.prepared","chicken-nuggets.jpg",True,899,"5 nuggets",240,15,14,12,0,480,"Chicken, water, wheat flour.","wheat",""),
    ("Honey Nut Cheerios","General Mills","016000275263","cereal","cereal.cold","cheerios.jpg",True,449,"1 cup",110,1.5,22,2,9,190,"Whole grain oats, sugar, honey.","wheat",""),
    ("Old Fashioned Oats","Quaker","030000010006","cereal","cereal.hot","rolled-oats.jpg",True,399,"0.5 cup",150,3,27,5,1,0,"100% whole grain rolled oats.","",""),
    ("Ketchup","Heinz","013000001243","condiments","condiments.sauce","ketchup.jpg",True,349,"1 tbsp",20,0,5,0,4,160,"Tomato concentrate, vinegar, corn syrup, salt.","",""),
    ("Mayonnaise","Hellmann's","048001213562","condiments","condiments.sauce","mayonnaise.jpg",True,549,"1 tbsp",90,10,0,0,0,90,"Soybean oil, water, eggs, vinegar, salt.","eggs,soy",""),
    ("Sriracha Hot Sauce","Huy Fong","024463061095","condiments","condiments.sauce","tabasco.jpg",True,399,"1 tsp",5,0,1,0,1,80,"Chili, sugar, salt, garlic, vinegar.","",""),
    ("Ranch Dressing","Hidden Valley","071100003413","condiments","condiments.dressing","ranch-dressing.jpg",True,449,"2 tbsp",130,14,2,0,1,260,"Vegetable oil, water, egg yolk, sugar, salt.","eggs,milk,soy",""),
    ("Sliced Turkey Breast","Oscar Mayer","044700028520","deli","deli.meat","turkey-breast.jpg",True,549,"2 oz",50,0.5,2,9,2,530,"Turkey breast, water, modified food starch.","",""),
    ("Rotisserie Chicken","H-E-B","041220955701","deli","deli.prepared","chicken-breast.jpg",True,699,"3 oz",140,7,1,19,0,460,"Chicken, water, seasoning, salt, spices.","",""),
]

def psql(sql):
    r = subprocess.run(["sudo","-u","postgres","psql","-d","hackthecart","-t","-A","-c",sql],capture_output=True,text=True)
    return r.stdout.strip()

def main():
    print(f"Seeding {len(P)} products...")
    random.seed(42)

    # Clear old seeded data (keep id > 15 slot open)
    psql("DELETE FROM price_observation WHERE canonical_id::int > 15")
    psql("DELETE FROM product_nutrition WHERE canonical_product_id > 15")
    psql("DELETE FROM product_ingredients WHERE canonical_product_id > 15")
    psql("DELETE FROM snap_eligibility WHERE canonical_product_id > 15")
    psql("DELETE FROM equivalence_group WHERE id NOT IN (SELECT id FROM equivalence_group LIMIT 0)")
    psql("DELETE FROM canonical_products WHERE id > 15")

    meili_docs = []

    for i, p in enumerate(P):
        name,brand,upc,cat,cat_path,img,snap,base,serving,cal,fat,carb,prot,sugar,sodium,ingr,allergens_csv,tags_csv = p
        image_url = f"{IMG}/{img}"

        # Insert product, get auto-generated ID
        esc_name = name.replace("'","''")
        esc_brand = brand.replace("'","''")
        esc_ingr = ingr.replace("'","''")

        pid = psql(f"INSERT INTO canonical_products (name,brand,upc,category,image_url) VALUES ('{esc_name}','{esc_brand}','{upc}','{cat}','{image_url}') RETURNING id")
        if not pid:
            print(f"FAILED to insert {name}")
            continue

        # Nutrition
        psql(f"INSERT INTO product_nutrition (canonical_product_id,serving_size_text,calories,total_fat_g,saturated_fat_g,sodium_mg,total_carbs_g,fiber_g,sugar_g,protein_g) VALUES ({pid},'{serving}',{cal},{fat},{fat*0.35:.1f},{sodium},{carb},{carb*0.1:.1f},{sugar},{prot})")

        # Ingredients
        allergens = [a for a in allergens_csv.split(',') if a]
        tags = [t for t in tags_csv.split(',') if t]
        a_arr = "ARRAY[" + ",".join(f"'{a}'" for a in allergens) + "]::text[]" if allergens else "'{}'::text[]"
        psql(f"INSERT INTO product_ingredients (canonical_product_id,ingredients_text,allergens) VALUES ({pid},'{esc_ingr}',{a_arr})")

        # SNAP
        psql(f"INSERT INTO snap_eligibility (canonical_product_id,snap_eligible,wic_eligible) VALUES ({pid},{str(snap).lower()},false)")

        # Equivalence group
        cats = cat_path.split('.')
        cat_arr = "ARRAY[" + ",".join(f"'{c}'" for c in cats) + "]::text[]"
        psql(f"INSERT INTO equivalence_group (id,name,category_path,canonical_ids) VALUES ('{pid}','{esc_name}',{cat_arr},ARRAY['{pid}']::text[]) ON CONFLICT (id) DO UPDATE SET name=EXCLUDED.name")

        # Price observations for 13 stores
        for j,(sid,sname) in enumerate(STORES):
            variance = ((i*7+j*13)%30)-15
            price = max(29, int(base*(1+variance/100)))
            on_sale = (i+j)%8==0
            psql(f"INSERT INTO price_observation (store_id,canonical_id,price_cents,on_sale,observed_at) VALUES ('{sid}','{pid}',{price},{str(on_sale).lower()},NOW()-INTERVAL '{j} hours')")

        # Meilisearch doc
        prices_list = [max(29,int(base*(1+((i*7+j*13)%30-15)/100))) for j in range(len(STORES))]
        meili_docs.append({
            "id": pid,
            "equivalence_group_id": pid,
            "name": name,
            "brand": brand,
            "category_path": cat_path,
            "snap_eligible": snap,
            "dietary_tags": tags,
            "image_url": image_url,
            "min_price_cents": min(prices_list),
            "max_price_cents": max(prices_list),
            "price_per_unit_cents": 0,
            "popularity_score": 50+random.randint(0,50),
            "trending_delta_7d": random.randint(-5,10),
            "store_breakdown": [
                {"store_id":sid,"store_name":sname,"price_cents":max(29,int(base*(1+((i*7+j*13)%30-15)/100))),"on_sale":(i+j)%8==0}
                for j,(sid,sname) in enumerate(STORES)
            ],
        })
        print(f"  [{pid}] {name}")

    # Push to Meilisearch (replace all)
    print(f"\nPushing {len(meili_docs)} docs to Meilisearch...")
    req = urllib.request.Request(
        f"{MEILI_URL}/indexes/products/documents?primaryKey=id",
        data=json.dumps(meili_docs).encode(),
        headers={"Authorization":f"Bearer {MEILI_KEY}","Content-Type":"application/json"},
        method="PUT"
    )
    resp = urllib.request.urlopen(req)
    print(f"Meilisearch: {resp.status}")

    time.sleep(2)

    # Verify
    print("\n=== Verification ===")
    print(f"Products: {psql('SELECT COUNT(*) FROM canonical_products')}")
    print(f"Nutrition: {psql('SELECT COUNT(*) FROM product_nutrition')}")
    print(f"Ingredients: {psql('SELECT COUNT(*) FROM product_ingredients')}")
    print(f"SNAP: {psql('SELECT COUNT(*) FROM snap_eligibility')}")
    print(f"Equivalence groups: {psql('SELECT COUNT(*) FROM equivalence_group')}")
    print(f"Price observations: {psql('SELECT COUNT(*) FROM price_observation')}")

    req2 = urllib.request.Request(f"{MEILI_URL}/indexes/products/stats",headers={"Authorization":f"Bearer {MEILI_KEY}"})
    resp2 = urllib.request.urlopen(req2)
    stats = json.loads(resp2.read())
    print(f"Meilisearch products: {stats['numberOfDocuments']}")
    print("\nDone!")

if __name__=="__main__":
    main()
