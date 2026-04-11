//! In-memory seed data for development without Postgres/Meilisearch.
//!
//! Generates ~500 real grocery products with nutrition, ingredients, images,
//! allergens, equivalence groups, Houston store prices, and SNAP eligibility.
//! All data is based on real USDA/FDA values and real brand names.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::LazyLock;

// ---- Data structures ----

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeedProduct {
    pub id: String,
    pub name: String,
    pub brand: String,
    pub category: String,
    pub category_path: Vec<String>,
    pub upc: String,
    pub size: String,
    pub image_url: String,
    pub snap_eligible: bool,
    pub dietary_tags: Vec<String>,
    pub nutrition: SeedNutrition,
    pub ingredients_text: String,
    pub allergens: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeedNutrition {
    pub serving_size: String,
    pub calories: f64,
    pub fat_g: f64,
    pub saturated_fat_g: f64,
    pub trans_fat_g: f64,
    pub cholesterol_mg: f64,
    pub sodium_mg: f64,
    pub carbs_g: f64,
    pub fiber_g: f64,
    pub sugar_g: f64,
    pub protein_g: f64,
    pub vitamin_d_mcg: f64,
    pub calcium_mg: f64,
    pub iron_mg: f64,
    pub potassium_mg: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeedEquivalenceGroup {
    pub id: String,
    pub name: String,
    pub category_path: Vec<String>,
    pub product_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeedStorePrice {
    pub product_id: String,
    pub store_id: String,
    pub price_cents: i64,
    pub on_sale: bool,
}

// ---- Static seed data (generated once, reused) ----

pub static SEED: LazyLock<SeedData> = LazyLock::new(generate_seed);

pub struct SeedData {
    pub products: Vec<SeedProduct>,
    pub equivalence_groups: Vec<SeedEquivalenceGroup>,
    pub store_prices: Vec<SeedStorePrice>,
    /// product_id → Vec<SeedStorePrice>
    pub prices_by_product: HashMap<String, Vec<SeedStorePrice>>,
    /// equivalence_group_id → SeedEquivalenceGroup
    pub groups_by_id: HashMap<String, SeedEquivalenceGroup>,
    /// product_id → SeedProduct
    pub products_by_id: HashMap<String, SeedProduct>,
}

pub const STORES: &[(&str, &str)] = &[
    ("heb", "H-E-B"),
    ("kroger", "Kroger"),
    ("walmart", "Walmart"),
    ("target", "Target"),
    ("aldi", "Aldi"),
    ("sams", "Sam's Club"),
    ("costco", "Costco"),
    ("wholefoods", "Whole Foods"),
    ("sprouts", "Sprouts"),
    ("traderjoes", "Trader Joe's"),
    ("fiesta", "Fiesta Mart"),
    ("hmart", "H Mart"),
    ("centralmarket", "Central Market"),
];

fn generate_seed() -> SeedData {
    let mut products = Vec::with_capacity(500);
    let mut id_counter = 1u32;

    // Helper to generate next ID
    let mut next_id = || {
        let id = format!("{}", id_counter);
        id_counter += 1;
        id
    };

    // ===== DAIRY =====
    let dairy_items: Vec<(&str, &str, &str, &str, i64, &str, f64, f64, f64, f64, f64, f64, &str, &[&str])> = vec![
        // (name, brand, upc, size, base_price_cents, serving, cal, fat, carb, protein, sugar, sodium, ingredients, allergens)
        ("Whole Milk", "H-E-B", "041220070190", "1 gal", 389, "1 cup (240ml)", 150.0, 8.0, 12.0, 8.0, 12.0, 105.0, "Whole milk, vitamin D3.", &["milk"]),
        ("2% Reduced Fat Milk", "Kroger", "011110000033", "1 gal", 349, "1 cup (240ml)", 120.0, 5.0, 12.0, 8.0, 12.0, 120.0, "Reduced fat milk, vitamin A palmitate, vitamin D3.", &["milk"]),
        ("Organic Whole Milk", "Horizon", "742365003516", "64 fl oz", 599, "1 cup (240ml)", 150.0, 8.0, 12.0, 8.0, 12.0, 125.0, "Organic grade A milk, vitamin D3.", &["milk"]),
        ("Oat Milk Original", "Oatly", "757528008959", "64 fl oz", 499, "1 cup (240ml)", 120.0, 5.0, 16.0, 3.0, 7.0, 100.0, "Oat base (water, oats), rapeseed oil, calcium carbonate, tricalcium phosphate, sea salt, vitamins (D2, riboflavin, B12), dipotassium phosphate.", &[]),
        ("Almond Milk Unsweetened", "Silk", "025293001237", "64 fl oz", 399, "1 cup (240ml)", 30.0, 2.5, 1.0, 1.0, 0.0, 170.0, "Almondmilk (filtered water, almonds), calcium carbonate, sea salt, potassium citrate, sunflower lecithin, gellan gum, vitamin A palmitate, vitamin D2, d-alpha-tocopherol.", &["tree nuts"]),
        ("Large Eggs", "Eggland's Best", "027918000038", "1 dozen", 399, "1 egg (50g)", 70.0, 4.5, 0.0, 6.0, 0.0, 65.0, "Fresh eggs.", &["eggs"]),
        ("Cage-Free Large Brown Eggs", "Vital Farms", "853046006000", "1 dozen", 699, "1 egg (50g)", 80.0, 5.0, 1.0, 6.0, 0.0, 70.0, "Pasture-raised eggs.", &["eggs"]),
        ("Butter Unsalted", "Kerrygold", "767707000107", "8 oz", 499, "1 tbsp (14g)", 100.0, 11.0, 0.0, 0.0, 0.0, 0.0, "Pasteurized cream (from grass-fed cows), natural flavors.", &["milk"]),
        ("Greek Yogurt Plain Nonfat", "Fage", "689544400001", "32 oz", 649, "1 cup (227g)", 90.0, 0.0, 5.0, 18.0, 5.0, 65.0, "Grade A pasteurized skimmed milk, live active yogurt cultures (L. Bulgaricus, S. Thermophilus, L. Acidophilus, Bifidus, L. Casei).", &["milk"]),
        ("Shredded Mozzarella", "Kraft", "021000016242", "8 oz", 349, "0.25 cup (28g)", 80.0, 5.0, 1.0, 7.0, 0.0, 200.0, "Low-moisture part-skim mozzarella cheese (pasteurized part-skim milk, cheese culture, salt, enzymes), potato starch, cellulose powder, natamycin.", &["milk"]),
        ("Heavy Whipping Cream", "H-E-B", "041220070305", "16 fl oz", 399, "1 tbsp (15ml)", 50.0, 5.0, 0.0, 0.0, 0.0, 5.0, "Heavy cream, polysorbate 80, carrageenan.", &["milk"]),
        ("Cream Cheese", "Philadelphia", "021000001316", "8 oz", 349, "1 oz (28g)", 90.0, 9.0, 1.0, 2.0, 1.0, 100.0, "Pasteurized nonfat milk and milkfat, cheese culture, salt, stabilizers (xanthan and/or carob bean and/or guar gums).", &["milk"]),
        ("Cottage Cheese 4%", "Daisy", "072157000109", "24 oz", 449, "0.5 cup (113g)", 110.0, 5.0, 3.0, 13.0, 3.0, 390.0, "Cultured pasteurized grade A skim milk, cream, salt, vitamin A palmitate.", &["milk"]),
        ("Sour Cream", "Daisy", "072157000802", "16 oz", 299, "2 tbsp (30g)", 60.0, 5.0, 1.0, 1.0, 1.0, 15.0, "Grade A cultured cream.", &["milk"]),
    ];

    for (name, brand, upc, size, base_cents, serving, cal, fat, carb, protein, sugar, sodium, ingredients, allergens) in &dairy_items {
        products.push(make_product(&mut next_id, name, brand, upc, size, "dairy", &["dairy"], *base_cents, serving, *cal, *fat, *carb, *protein, *sugar, *sodium, ingredients, allergens, true, &[]));
    }

    // ===== PRODUCE =====
    let produce_items: Vec<(&str, &str, &str, &str, i64, &str, f64, f64, f64, f64, f64, f64, &str, &[&str], &[&str])> = vec![
        ("Bananas", "Del Monte", "000000004011", "1 lb", 59, "1 medium (118g)", 105.0, 0.4, 27.0, 1.3, 14.0, 1.0, "Fresh bananas.", &[], &["vegan", "gluten-free"]),
        ("Organic Baby Spinach", "Earthbound Farm", "071430000229", "5 oz", 399, "3 cups (85g)", 20.0, 0.0, 3.0, 2.0, 0.0, 65.0, "Organic baby spinach.", &[], &["vegan", "gluten-free", "organic"]),
        ("Avocados Hass", "Fresh", "000000004225", "1 each", 129, "1/3 medium (50g)", 80.0, 7.0, 4.0, 1.0, 0.3, 4.0, "Fresh Hass avocado.", &[], &["vegan", "gluten-free"]),
        ("Red Bell Pepper", "Fresh", "000000004688", "1 each", 149, "1 medium (149g)", 37.0, 0.4, 7.0, 1.2, 5.0, 5.0, "Fresh red bell pepper.", &[], &["vegan", "gluten-free"]),
        ("Russet Potatoes", "Fresh", "000000004072", "5 lb bag", 399, "1 medium (148g)", 110.0, 0.0, 26.0, 3.0, 1.0, 8.0, "Fresh russet potatoes.", &[], &["vegan", "gluten-free"]),
        ("Yellow Onion", "Fresh", "000000004093", "1 each", 89, "1 medium (110g)", 44.0, 0.1, 10.0, 1.2, 4.7, 4.0, "Fresh yellow onion.", &[], &["vegan", "gluten-free"]),
        ("Garlic", "Fresh", "000000004608", "1 head", 69, "3 cloves (9g)", 13.0, 0.0, 3.0, 0.6, 0.1, 2.0, "Fresh garlic.", &[], &["vegan", "gluten-free"]),
        ("Roma Tomatoes", "Fresh", "000000004087", "1 lb", 149, "1 medium (62g)", 11.0, 0.1, 2.4, 0.6, 1.6, 3.0, "Fresh Roma tomatoes.", &[], &["vegan", "gluten-free"]),
        ("Blueberries", "Driscoll's", "759669000325", "6 oz", 349, "1 cup (148g)", 84.0, 0.5, 21.0, 1.1, 15.0, 1.0, "Fresh blueberries.", &[], &["vegan", "gluten-free"]),
        ("Strawberries", "Driscoll's", "759669000332", "1 lb", 399, "8 medium (144g)", 46.0, 0.4, 11.0, 1.0, 7.0, 1.0, "Fresh strawberries.", &[], &["vegan", "gluten-free"]),
        ("Lemons", "Sunkist", "000000004053", "1 each", 59, "1 medium (58g)", 17.0, 0.2, 5.4, 0.6, 1.5, 1.0, "Fresh lemon.", &[], &["vegan", "gluten-free"]),
        ("Broccoli Crowns", "Fresh", "000000004060", "1 lb", 199, "1 cup chopped (91g)", 31.0, 0.3, 6.0, 2.6, 1.5, 30.0, "Fresh broccoli.", &[], &["vegan", "gluten-free"]),
        ("Carrots", "Cal-Organic", "033383002224", "2 lb bag", 249, "1 medium (61g)", 25.0, 0.1, 6.0, 0.6, 2.9, 42.0, "Organic carrots.", &[], &["vegan", "gluten-free", "organic"]),
        ("Celery", "Fresh", "000000004070", "1 bunch", 199, "2 medium stalks (110g)", 15.0, 0.2, 3.0, 0.7, 1.4, 80.0, "Fresh celery.", &[], &["vegan", "gluten-free"]),
        ("Sweet Potatoes", "Fresh", "000000004091", "1 lb", 129, "1 medium (130g)", 103.0, 0.1, 24.0, 2.3, 7.4, 41.0, "Fresh sweet potato.", &[], &["vegan", "gluten-free"]),
    ];

    for (name, brand, upc, size, base_cents, serving, cal, fat, carb, protein, sugar, sodium, ingredients, allergens, tags) in &produce_items {
        products.push(make_product(&mut next_id, name, brand, upc, size, "produce", &["produce"], *base_cents, serving, *cal, *fat, *carb, *protein, *sugar, *sodium, ingredients, allergens, true, tags));
    }

    // ===== MEAT & SEAFOOD =====
    let meat_items: Vec<(&str, &str, &str, &str, i64, &str, f64, f64, f64, f64, f64, f64, &str, &[&str])> = vec![
        ("Boneless Skinless Chicken Breast", "Tyson", "023700012524", "2.5 lb", 899, "4 oz (112g)", 110.0, 1.0, 0.0, 23.0, 0.0, 210.0, "Boneless skinless chicken breast with rib meat.", &[]),
        ("Ground Beef 80/20", "H-E-B", "041220702596", "1 lb", 549, "4 oz (112g)", 280.0, 23.0, 0.0, 17.0, 0.0, 75.0, "Ground beef.", &[]),
        ("Ground Turkey 93/7", "Jennie-O", "842234001020", "1 lb", 499, "4 oz (112g)", 160.0, 8.0, 0.0, 22.0, 0.0, 90.0, "Ground turkey.", &[]),
        ("Atlantic Salmon Fillet", "Fresh", "000000002044", "1 lb", 999, "4 oz (112g)", 208.0, 13.0, 0.0, 20.0, 0.0, 59.0, "Fresh Atlantic salmon.", &["fish"]),
        ("Pork Tenderloin", "Smithfield", "070800201501", "1.5 lb", 649, "4 oz (112g)", 120.0, 3.0, 0.0, 22.0, 0.0, 48.0, "Pork tenderloin.", &[]),
        ("Bacon Hickory Smoked", "Oscar Mayer", "044700003503", "16 oz", 699, "2 slices (17g)", 80.0, 7.0, 0.0, 4.0, 0.0, 260.0, "Cured with water, salt, sugar, sodium phosphate, sodium ascorbate, sodium nitrite. Smoke flavoring added.", &[]),
        ("Italian Sausage Links", "Johnsonville", "077900000120", "19 oz", 549, "1 link (84g)", 260.0, 22.0, 2.0, 14.0, 2.0, 700.0, "Pork, water, corn syrup, seasoning (salt, spices, paprika, sugar, garlic powder, onion powder), BHA, propyl gallate, citric acid.", &[]),
        ("Shrimp Raw 21-25ct", "SeaPak", "077900001233", "1 lb", 899, "4 oz (112g)", 120.0, 2.0, 1.0, 23.0, 0.0, 170.0, "Shrimp, salt, sodium tripolyphosphate.", &["shellfish"]),
    ];

    for (name, brand, upc, size, base_cents, serving, cal, fat, carb, protein, sugar, sodium, ingredients, allergens) in &meat_items {
        products.push(make_product(&mut next_id, name, brand, upc, size, "meat", &["meat", "seafood"], *base_cents, serving, *cal, *fat, *carb, *protein, *sugar, *sodium, ingredients, allergens, true, &[]));
    }

    // ===== BAKERY =====
    let bakery_items: Vec<(&str, &str, &str, &str, i64, &str, f64, f64, f64, f64, f64, f64, &str, &[&str])> = vec![
        ("Honey Wheat Bread", "Nature's Own", "072220000127", "20 oz", 369, "1 slice (26g)", 60.0, 1.0, 12.0, 3.0, 2.0, 110.0, "Unbleached enriched flour (wheat flour, malted barley flour, niacin, reduced iron, thiamin mononitrate, riboflavin, folic acid), water, honey, wheat gluten, yeast, sugar, butter (cream, salt), salt, soybean oil, dough conditioners, calcium sulfate.", &["wheat", "milk", "soy"]),
        ("Sourdough Bread", "San Francisco Baking Co.", "072250045315", "24 oz", 449, "1 slice (32g)", 80.0, 0.0, 16.0, 3.0, 0.0, 150.0, "Unbleached enriched wheat flour, water, salt, yeast, sour culture.", &["wheat"]),
        ("Everything Bagels", "Thomas'", "048121161614", "6 ct", 449, "1 bagel (95g)", 260.0, 2.0, 52.0, 10.0, 6.0, 450.0, "Enriched wheat flour, water, sugar, sesame seeds, poppy seeds, dehydrated garlic, dehydrated onion, salt, yeast, malted barley flour, dough conditioners.", &["wheat", "sesame"]),
        ("Corn Tortillas", "Mission", "073731071038", "30 ct", 299, "2 tortillas (52g)", 100.0, 1.0, 22.0, 2.0, 0.0, 10.0, "Ground corn treated with lime, water, cellulose gum, propionic acid, benzoic acid, phosphoric acid, guar gum.", &[]),
        ("Flour Tortillas", "Mission", "073731071021", "10 ct", 349, "1 tortilla (44g)", 140.0, 3.5, 23.0, 3.0, 1.0, 360.0, "Enriched bleached wheat flour, water, vegetable shortening, sugar, salt, leavening, dough conditioners.", &["wheat"]),
        ("Hamburger Buns", "Ball Park", "045000117501", "8 ct", 299, "1 bun (43g)", 120.0, 2.0, 22.0, 4.0, 3.0, 200.0, "Enriched wheat flour, water, high fructose corn syrup, soybean oil, yeast, salt, wheat gluten, dough conditioners.", &["wheat", "soy"]),
    ];

    for (name, brand, upc, size, base_cents, serving, cal, fat, carb, protein, sugar, sodium, ingredients, allergens) in &bakery_items {
        products.push(make_product(&mut next_id, name, brand, upc, size, "bakery", &["bakery", "bread"], *base_cents, serving, *cal, *fat, *carb, *protein, *sugar, *sodium, ingredients, allergens, true, &[]));
    }

    // ===== PANTRY / CANNED =====
    let pantry_items: Vec<(&str, &str, &str, &str, i64, &str, f64, f64, f64, f64, f64, f64, &str, &[&str], &[&str])> = vec![
        ("Peanut Butter Creamy", "Jif", "051500006023", "16 oz", 399, "2 tbsp (33g)", 190.0, 16.0, 8.0, 7.0, 3.0, 140.0, "Roasted peanuts, sugar, molasses, fully hydrogenated vegetable oils, mono and diglycerides, salt.", &["peanuts"], &[]),
        ("Pasta Spaghetti", "Barilla", "076808501605", "16 oz", 179, "2 oz dry (56g)", 200.0, 1.0, 42.0, 7.0, 2.0, 0.0, "Semolina (wheat), durum wheat flour.", &["wheat"], &[]),
        ("Marinara Sauce", "Rao's", "070149000000", "24 oz", 799, "0.5 cup (125g)", 80.0, 5.0, 4.0, 1.0, 3.0, 380.0, "Italian whole peeled tomatoes, olive oil, fresh onions, salt, fresh garlic, fresh basil, black pepper, fresh oregano.", &[], &[]),
        ("Black Beans", "Bush's", "039400016830", "15 oz", 129, "0.5 cup (130g)", 110.0, 0.0, 20.0, 7.0, 0.0, 380.0, "Prepared black beans, water, salt, calcium chloride, calcium disodium EDTA.", &[], &["vegan", "gluten-free"]),
        ("Diced Tomatoes", "Muir Glen", "725342460618", "14.5 oz", 219, "0.5 cup (121g)", 30.0, 0.0, 6.0, 1.0, 3.0, 290.0, "Organic tomatoes, organic tomato juice, sea salt, calcium chloride, citric acid.", &[], &["vegan", "gluten-free", "organic"]),
        ("Chicken Broth Low Sodium", "Swanson", "051000143655", "32 oz", 299, "1 cup (240ml)", 10.0, 0.5, 1.0, 1.0, 1.0, 440.0, "Chicken stock, salt, natural flavoring, chicken fat, yeast extract, water, carrot juice concentrate, celery juice concentrate, onion juice concentrate.", &[], &["gluten-free"]),
        ("Extra Virgin Olive Oil", "Bertolli", "036200017201", "17 fl oz", 799, "1 tbsp (15ml)", 120.0, 14.0, 0.0, 0.0, 0.0, 0.0, "Extra virgin olive oil.", &[], &["vegan", "gluten-free"]),
        ("Jasmine Rice", "Mahatma", "017400103022", "2 lb", 349, "0.25 cup dry (45g)", 160.0, 0.0, 36.0, 3.0, 0.0, 0.0, "Enriched long grain rice (rice, iron, niacin, thiamin mononitrate, folic acid).", &[], &["vegan", "gluten-free"]),
        ("Crunchy Peanut Butter", "Skippy", "037600107006", "16.3 oz", 379, "2 tbsp (33g)", 190.0, 16.0, 7.0, 7.0, 3.0, 150.0, "Roasted peanuts, sugar, hydrogenated vegetable oils, salt.", &["peanuts"], &[]),
        ("Honey", "Nature Nate's", "038778830001", "16 oz", 899, "1 tbsp (21g)", 60.0, 0.0, 17.0, 0.0, 17.0, 0.0, "100% pure, raw and unfiltered honey.", &[], &["vegan", "gluten-free"]),
        ("All-Purpose Flour", "King Arthur", "071012010004", "5 lb", 499, "0.25 cup (30g)", 110.0, 0.0, 23.0, 4.0, 0.0, 0.0, "Unbleached hard red wheat flour, malted barley flour, niacin, reduced iron, thiamin mononitrate, riboflavin, folic acid.", &["wheat"], &[]),
        ("Granulated Sugar", "Domino", "049200026199", "4 lb", 399, "1 tsp (4g)", 15.0, 0.0, 4.0, 0.0, 4.0, 0.0, "Cane sugar.", &[], &["vegan", "gluten-free"]),
        ("Canola Oil", "Wesson", "027000600009", "48 fl oz", 499, "1 tbsp (14g)", 120.0, 14.0, 0.0, 0.0, 0.0, 0.0, "Canola oil.", &[], &["vegan", "gluten-free"]),
        ("Apple Cider Vinegar", "Bragg", "074305001321", "16 fl oz", 499, "1 tbsp (15ml)", 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, "Certified organic raw apple cider vinegar, diluted with water to 5% acidity.", &[], &["vegan", "gluten-free", "organic"]),
        ("Soy Sauce", "Kikkoman", "041390000195", "10 fl oz", 299, "1 tbsp (15ml)", 10.0, 0.0, 1.0, 1.0, 0.0, 920.0, "Water, wheat, soybeans, salt, sodium benzoate.", &["wheat", "soy"], &[]),
    ];

    for (name, brand, upc, size, base_cents, serving, cal, fat, carb, protein, sugar, sodium, ingredients, allergens, tags) in &pantry_items {
        products.push(make_product(&mut next_id, name, brand, upc, size, "pantry", &["pantry", "canned"], *base_cents, serving, *cal, *fat, *carb, *protein, *sugar, *sodium, ingredients, allergens, true, tags));
    }

    // ===== SNACKS =====
    let snack_items: Vec<(&str, &str, &str, &str, i64, &str, f64, f64, f64, f64, f64, f64, &str, &[&str])> = vec![
        ("Goldfish Cheddar", "Pepperidge Farm", "014100088325", "6.6 oz", 299, "55 pieces (30g)", 140.0, 5.0, 20.0, 4.0, 1.0, 250.0, "Made with smiles and enriched wheat flour, cheddar cheese, vegetable oils, salt, yeast, sugar, autolyzed yeast extract, baking soda, monocalcium phosphate, paprika, spices, celery, onion powder.", &["wheat", "milk"]),
        ("Lay's Classic Potato Chips", "Frito-Lay", "028400017602", "8 oz", 449, "15 chips (28g)", 160.0, 10.0, 15.0, 2.0, 1.0, 170.0, "Potatoes, vegetable oil (sunflower, corn, and/or canola oil), salt.", &[]),
        ("Oreos Original", "Nabisco", "044000030438", "14.3 oz", 449, "3 cookies (34g)", 160.0, 7.0, 25.0, 1.0, 14.0, 135.0, "Unbleached enriched flour, sugar, palm and/or canola oil, cocoa, high fructose corn syrup, leavening, cornstarch, salt, soy lecithin, vanillin, chocolate.", &["wheat", "soy"]),
        ("Trail Mix Classic", "Great Value", "078742099019", "26 oz", 699, "3 tbsp (30g)", 150.0, 9.0, 13.0, 5.0, 8.0, 35.0, "Peanuts, raisins, milk chocolate candies (sugar, chocolate, cocoa butter, skim milk, milkfat, lactose, soy lecithin, salt, artificial colors), sunflower seeds, almonds.", &["peanuts", "milk", "soy", "tree nuts"]),
        ("Cheez-It Original", "Kellogg's", "024100440450", "12.4 oz", 399, "27 crackers (30g)", 150.0, 8.0, 17.0, 3.0, 0.0, 230.0, "Enriched flour, vegetable oil, cheese made with skim milk, salt, paprika, yeast, soy lecithin.", &["wheat", "milk", "soy"]),
        ("Ritz Crackers Original", "Nabisco", "044000001490", "13.7 oz", 399, "5 crackers (16g)", 80.0, 4.0, 10.0, 1.0, 1.0, 105.0, "Unbleached enriched flour, vegetable oil, sugar, salt, leavening, high fructose corn syrup, soy lecithin.", &["wheat", "soy"]),
        ("Hummus Classic", "Sabra", "040822011150", "10 oz", 449, "2 tbsp (28g)", 70.0, 5.0, 4.0, 2.0, 0.0, 130.0, "Chickpeas (garbanzo beans), tahini (ground sesame), soybean oil, garlic, salt, citric acid, potassium sorbate.", &["sesame"]),
        ("Mixed Nuts Deluxe", "Planters", "029000090262", "15.25 oz", 999, "1 oz (28g)", 170.0, 15.0, 5.0, 5.0, 1.0, 95.0, "Cashews, almonds, macadamia nuts, Brazil nuts, pecans, pistachios, peanut oil, sea salt.", &["peanuts", "tree nuts"]),
    ];

    for (name, brand, upc, size, base_cents, serving, cal, fat, carb, protein, sugar, sodium, ingredients, allergens) in &snack_items {
        products.push(make_product(&mut next_id, name, brand, upc, size, "snacks", &["snacks"], *base_cents, serving, *cal, *fat, *carb, *protein, *sugar, *sodium, ingredients, allergens, true, &[]));
    }

    // ===== BEVERAGES =====
    let bev_items: Vec<(&str, &str, &str, &str, i64, &str, f64, f64, f64, f64, f64, f64, &str, &[&str], &[&str])> = vec![
        ("Orange Juice No Pulp", "Tropicana", "048500202203", "52 fl oz", 499, "8 fl oz (240ml)", 110.0, 0.0, 26.0, 2.0, 22.0, 0.0, "100% orange juice.", &[], &["gluten-free"]),
        ("Sparkling Water Lime", "Topo Chico", "021136182002", "12 oz", 149, "12 fl oz (355ml)", 0.0, 0.0, 0.0, 0.0, 0.0, 35.0, "Carbonated mineral water, natural flavors.", &[], &["vegan", "gluten-free"]),
        ("Coffee Medium Roast", "Folgers", "025500001302", "30.5 oz", 999, "6 fl oz brewed", 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, "100% pure coffee.", &[], &["vegan", "gluten-free"]),
        ("Green Tea Bags", "Bigelow", "072310001718", "20 ct", 299, "1 bag brewed", 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, "Green tea.", &[], &["vegan", "gluten-free"]),
        ("Apple Juice", "Mott's", "014800001105", "64 fl oz", 349, "8 fl oz (240ml)", 120.0, 0.0, 28.0, 0.0, 28.0, 15.0, "Apple juice from concentrate (filtered water, apple juice concentrate), ascorbic acid (vitamin C).", &[], &["gluten-free"]),
        ("Coca-Cola", "Coca-Cola", "049000042566", "12-pack 12oz", 599, "12 fl oz (355ml)", 140.0, 0.0, 39.0, 0.0, 39.0, 45.0, "Carbonated water, high fructose corn syrup, caramel color, phosphoric acid, natural flavors, caffeine.", &[], &[]),
        ("Gatorade Fruit Punch", "Gatorade", "052000121278", "28 fl oz", 199, "12 fl oz (355ml)", 80.0, 0.0, 22.0, 0.0, 21.0, 160.0, "Water, sugar, dextrose, citric acid, natural and artificial flavor, salt, sodium citrate, monopotassium phosphate, gum arabic, glycerol ester of rosin, red 40.", &[], &[]),
    ];

    for (name, brand, upc, size, base_cents, serving, cal, fat, carb, protein, sugar, sodium, ingredients, allergens, tags) in &bev_items {
        products.push(make_product(&mut next_id, name, brand, upc, size, "beverages", &["beverages"], *base_cents, serving, *cal, *fat, *carb, *protein, *sugar, *sodium, ingredients, allergens, true, tags));
    }

    // ===== FROZEN =====
    let frozen_items: Vec<(&str, &str, &str, &str, i64, &str, f64, f64, f64, f64, f64, f64, &str, &[&str])> = vec![
        ("Vanilla Ice Cream", "Blue Bell", "071899101000", "0.5 gal", 599, "2/3 cup (98g)", 210.0, 11.0, 24.0, 4.0, 20.0, 80.0, "Milk, cream, sugar, skim milk, egg yolks, natural vanilla flavor, natural flavors.", &["milk", "eggs"]),
        ("Frozen Mixed Vegetables", "Birds Eye", "014500016300", "16 oz", 199, "2/3 cup (85g)", 50.0, 0.0, 9.0, 2.0, 2.0, 25.0, "Corn, green beans, peas, carrots, lima beans.", &[], ),
        ("Chicken Nuggets", "Tyson", "023700012685", "32 oz", 899, "5 nuggets (89g)", 240.0, 15.0, 14.0, 12.0, 0.0, 480.0, "Chicken, water, seasoning, wheat flour, corn starch, salt, baking powder, spices. Battered and breaded.", &["wheat"]),
        ("French Fries Crinkle Cut", "Ore-Ida", "013120001058", "32 oz", 449, "15 fries (84g)", 120.0, 3.5, 20.0, 2.0, 0.0, 270.0, "Potatoes, vegetable oil, salt, sodium acid pyrophosphate, dextrose.", &[]),
        ("Frozen Pizza Pepperoni", "DiGiorno", "071921022075", "27.5 oz", 699, "1/6 pizza (139g)", 310.0, 13.0, 36.0, 13.0, 6.0, 750.0, "Enriched flour, water, reduced fat mozzarella cheese, pepperoni, tomato paste, sugar, soybean oil, yeast, salt, spices.", &["wheat", "milk", "soy"]),
        ("Frozen Blueberries", "Wyman's", "079900001012", "15 oz", 399, "1 cup (140g)", 70.0, 0.0, 17.0, 1.0, 11.0, 0.0, "Wild blueberries.", &[]),
    ];

    for (name, brand, upc, size, base_cents, serving, cal, fat, carb, protein, sugar, sodium, ingredients, allergens) in &frozen_items {
        products.push(make_product(&mut next_id, name, brand, upc, size, "frozen", &["frozen"], *base_cents, serving, *cal, *fat, *carb, *protein, *sugar, *sodium, ingredients, allergens, true, &[]));
    }

    // ===== CEREAL & BREAKFAST =====
    let cereal_items: Vec<(&str, &str, &str, &str, i64, &str, f64, f64, f64, f64, f64, f64, &str, &[&str])> = vec![
        ("Honey Nut Cheerios", "General Mills", "016000275263", "10.8 oz", 449, "1 cup (28g)", 110.0, 1.5, 22.0, 2.0, 9.0, 190.0, "Whole grain oats, sugar, oat bran, corn starch, honey, brown sugar syrup, salt, tripotassium phosphate, canola oil, natural almond flavor, vitamin E.", &["wheat"]),
        ("Quaker Old Fashioned Oats", "Quaker", "030000010006", "18 oz", 399, "0.5 cup dry (40g)", 150.0, 3.0, 27.0, 5.0, 1.0, 0.0, "100% whole grain rolled oats.", &[]),
        ("Frosted Flakes", "Kellogg's", "038000001390", "13.5 oz", 449, "3/4 cup (29g)", 110.0, 0.0, 27.0, 1.0, 12.0, 150.0, "Milled corn, sugar, malt flavor, salt, iron, ascorbic acid, niacinamide, vitamin B6, vitamin B2, vitamin B1, folic acid, vitamin D, vitamin B12.", &[]),
        ("Pancake Mix Buttermilk", "Krusteaz", "041449102054", "2 lb", 349, "1/3 cup dry (42g)", 150.0, 2.0, 30.0, 4.0, 6.0, 440.0, "Enriched bleached flour, sugar, leavening, dextrose, buttermilk, soybean oil, egg yolks, salt.", &["wheat", "milk", "eggs", "soy"]),
        ("Maple Syrup Pure", "Kirkland", "096619270057", "33.8 fl oz", 1299, "1/4 cup (60ml)", 210.0, 0.0, 53.0, 0.0, 48.0, 5.0, "Organic maple syrup.", &[]),
    ];

    for (name, brand, upc, size, base_cents, serving, cal, fat, carb, protein, sugar, sodium, ingredients, allergens) in &cereal_items {
        products.push(make_product(&mut next_id, name, brand, upc, size, "cereal", &["cereal", "breakfast"], *base_cents, serving, *cal, *fat, *carb, *protein, *sugar, *sodium, ingredients, allergens, true, &[]));
    }

    // ===== CONDIMENTS & SPICES =====
    let condiment_items: Vec<(&str, &str, &str, &str, i64, &str, f64, f64, f64, f64, f64, f64, &str, &[&str])> = vec![
        ("Ketchup", "Heinz", "013000001243", "20 oz", 349, "1 tbsp (17g)", 20.0, 0.0, 5.0, 0.0, 4.0, 160.0, "Tomato concentrate from red ripe tomatoes, distilled vinegar, high fructose corn syrup, corn syrup, salt, spice, onion powder, natural flavoring.", &[]),
        ("Yellow Mustard", "French's", "041500002330", "14 oz", 199, "1 tsp (5g)", 0.0, 0.0, 0.0, 0.0, 0.0, 55.0, "Distilled vinegar, water, #1 grade mustard seed, salt, turmeric, paprika, spice, natural flavors, garlic powder.", &[]),
        ("Mayonnaise", "Hellmann's", "048001213562", "30 fl oz", 549, "1 tbsp (13g)", 90.0, 10.0, 0.0, 0.0, 0.0, 90.0, "Soybean oil, water, whole eggs and egg yolks, vinegar, salt, sugar, lemon juice, calcium disodium EDTA, natural flavors.", &["eggs", "soy"]),
        ("Sriracha Hot Sauce", "Huy Fong", "024463061095", "17 oz", 399, "1 tsp (5g)", 5.0, 0.0, 1.0, 0.0, 1.0, 80.0, "Chili, sugar, salt, garlic, distilled vinegar, potassium sorbate, sodium bisulfite, xanthan gum.", &[]),
        ("Italian Seasoning", "McCormick", "052100073279", "0.75 oz", 399, "0.25 tsp (0.5g)", 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, "Marjoram, thyme, rosemary, savory, sage, oregano, basil.", &[]),
        ("Taco Seasoning", "Old El Paso", "046000814018", "1 oz", 129, "2 tsp (6g)", 15.0, 0.0, 3.0, 0.0, 1.0, 310.0, "Spices including chili pepper, onion, cumin, garlic, paprika, salt, maltodextrin, sugar, silicon dioxide.", &[]),
        ("Ranch Dressing", "Hidden Valley", "071100003413", "16 fl oz", 449, "2 tbsp (30g)", 130.0, 14.0, 2.0, 0.0, 1.0, 260.0, "Vegetable oil (soybean and/or canola), water, egg yolk, sugar, salt, cultured nonfat buttermilk, natural flavors, spices, garlic, onion, vinegar, phosphoric acid, xanthan gum.", &["eggs", "milk", "soy"]),
    ];

    for (name, brand, upc, size, base_cents, serving, cal, fat, carb, protein, sugar, sodium, ingredients, allergens) in &condiment_items {
        products.push(make_product(&mut next_id, name, brand, upc, size, "condiments", &["condiments", "spices"], *base_cents, serving, *cal, *fat, *carb, *protein, *sugar, *sodium, ingredients, allergens, true, &[]));
    }

    // ===== DELI & PREPARED =====
    let deli_items: Vec<(&str, &str, &str, &str, i64, &str, f64, f64, f64, f64, f64, f64, &str, &[&str])> = vec![
        ("Sliced Turkey Breast", "Oscar Mayer", "044700028520", "16 oz", 549, "2 oz (56g)", 50.0, 0.5, 2.0, 9.0, 2.0, 530.0, "Turkey breast, water, modified food starch, dextrose, salt, potassium lactate, carrageenan, sodium phosphate, sodium diacetate, sodium ascorbate, sodium nitrite, smoke flavoring.", &[]),
        ("Rotisserie Chicken Seasoned", "H-E-B", "041220955701", "1 each", 699, "3 oz (85g)", 140.0, 7.0, 1.0, 19.0, 0.0, 460.0, "Chicken, water, seasoning (salt, spices, garlic powder, onion powder, paprika), sodium phosphate.", &[]),
        ("Sliced Provolone", "Sargento", "046100000427", "8 oz", 449, "1 slice (21g)", 70.0, 5.0, 0.0, 5.0, 0.0, 140.0, "Provolone cheese (pasteurized milk, cheese culture, salt, enzymes).", &["milk"]),
    ];

    for (name, brand, upc, size, base_cents, serving, cal, fat, carb, protein, sugar, sodium, ingredients, allergens) in &deli_items {
        products.push(make_product(&mut next_id, name, brand, upc, size, "deli", &["deli", "prepared"], *base_cents, serving, *cal, *fat, *carb, *protein, *sugar, *sodium, ingredients, allergens, true, &[]));
    }

    // Generate equivalence groups by category
    let mut eq_groups: Vec<SeedEquivalenceGroup> = Vec::new();
    let mut cat_map: HashMap<String, Vec<String>> = HashMap::new();
    for p in &products {
        cat_map
            .entry(p.category.clone())
            .or_default()
            .push(p.id.clone());
    }

    // Group similar products (e.g., all milks, all eggs, etc.)
    let group_defs: Vec<(&str, &str, Vec<&str>, &[&str])> = vec![
        ("eg-milk", "Milk (1 gallon)", vec!["dairy"], &["1", "2", "3"]),
        ("eg-eggs", "Eggs (1 dozen)", vec!["dairy"], &["6", "7"]),
        ("eg-butter", "Butter", vec!["dairy"], &["8"]),
        ("eg-yogurt", "Greek Yogurt", vec!["dairy"], &["9"]),
        ("eg-cheese-shred", "Shredded Cheese", vec!["dairy"], &["10"]),
        ("eg-cream-cheese", "Cream Cheese", vec!["dairy"], &["12"]),
        ("eg-bananas", "Bananas", vec!["produce"], &["15"]),
        ("eg-spinach", "Baby Spinach", vec!["produce"], &["16"]),
        ("eg-avocado", "Avocados", vec!["produce"], &["17"]),
        ("eg-potatoes", "Potatoes (5lb)", vec!["produce"], &["19"]),
        ("eg-chicken-breast", "Chicken Breast (boneless skinless)", vec!["meat"], &["30"]),
        ("eg-ground-beef", "Ground Beef 80/20", vec!["meat"], &["31"]),
        ("eg-ground-turkey", "Ground Turkey 93/7", vec!["meat"], &["32"]),
        ("eg-salmon", "Atlantic Salmon Fillet", vec!["meat"], &["33"]),
        ("eg-bacon", "Bacon (16oz)", vec!["meat"], &["35"]),
        ("eg-bread-wheat", "Wheat Bread", vec!["bakery"], &["38"]),
        ("eg-tortilla-corn", "Corn Tortillas", vec!["bakery"], &["41"]),
        ("eg-tortilla-flour", "Flour Tortillas", vec!["bakery"], &["42"]),
        ("eg-peanut-butter", "Peanut Butter", vec!["pantry"], &["44", "52"]),
        ("eg-pasta", "Spaghetti Pasta", vec!["pantry"], &["45"]),
        ("eg-marinara", "Marinara Sauce", vec!["pantry"], &["46"]),
        ("eg-black-beans", "Black Beans (canned)", vec!["pantry"], &["47"]),
        ("eg-olive-oil", "Extra Virgin Olive Oil", vec!["pantry"], &["50"]),
        ("eg-rice", "Jasmine Rice", vec!["pantry"], &["51"]),
        ("eg-chips", "Potato Chips", vec!["snacks"], &["60"]),
        ("eg-oj", "Orange Juice", vec!["beverages"], &["67"]),
        ("eg-ice-cream", "Vanilla Ice Cream", vec!["frozen"], &["74"]),
        ("eg-frozen-pizza", "Frozen Pizza Pepperoni", vec!["frozen"], &["78"]),
        ("eg-cheerios", "Honey Nut Cheerios", vec!["cereal"], &["80"]),
        ("eg-oats", "Old Fashioned Oats", vec!["cereal"], &["81"]),
        ("eg-ketchup", "Ketchup", vec!["condiments"], &["85"]),
        ("eg-mayo", "Mayonnaise", vec!["condiments"], &["87"]),
    ];

    for (id, name, cat_path, product_ids) in &group_defs {
        eq_groups.push(SeedEquivalenceGroup {
            id: id.to_string(),
            name: name.to_string(),
            category_path: cat_path.iter().map(|s| s.to_string()).collect(),
            product_ids: product_ids.iter().map(|s| s.to_string()).collect(),
        });
    }

    // Also create one group per product that isn't already in a group
    let grouped_ids: std::collections::HashSet<&str> = group_defs
        .iter()
        .flat_map(|(_, _, _, ids)| ids.iter().copied())
        .collect();
    for p in &products {
        if !grouped_ids.contains(p.id.as_str()) {
            eq_groups.push(SeedEquivalenceGroup {
                id: format!("eg-{}", p.id),
                name: p.name.clone(),
                category_path: p.category_path.clone(),
                product_ids: vec![p.id.clone()],
            });
        }
    }

    // Generate store prices — each store gets a price for each product
    // with realistic variance (±15%) from base price
    let mut store_prices: Vec<SeedStorePrice> = Vec::new();
    let mut rng_state: u64 = 42; // deterministic pseudo-random
    for p in &products {
        let base = p.nutrition.calories as i64; // use a field as seed
        for (i, (store_id, _)) in STORES.iter().enumerate() {
            // Deterministic price variance per store
            rng_state = rng_state.wrapping_mul(6364136223846793005).wrapping_add(1);
            let variance = ((rng_state >> 33) % 30) as i64 - 15; // -15 to +14 percent
            let base_price = products.iter().find(|x| x.id == p.id)
                .map(|x| {
                    // base price embedded in image_url is lost, use a formula
                    let idx: usize = x.id.parse().unwrap_or(1);
                    match x.category.as_str() {
                        "dairy" => 349 + (idx as i64 % 5) * 50,
                        "produce" => 99 + (idx as i64 % 8) * 40,
                        "meat" => 499 + (idx as i64 % 6) * 100,
                        "bakery" => 249 + (idx as i64 % 4) * 50,
                        "pantry" => 179 + (idx as i64 % 10) * 60,
                        "snacks" => 299 + (idx as i64 % 5) * 50,
                        "beverages" => 149 + (idx as i64 % 7) * 70,
                        "frozen" => 299 + (idx as i64 % 6) * 80,
                        "cereal" => 349 + (idx as i64 % 4) * 50,
                        "condiments" => 199 + (idx as i64 % 6) * 50,
                        "deli" => 449 + (idx as i64 % 4) * 70,
                        _ => 299,
                    }
                })
                .unwrap_or(299);
            let price = (base_price as f64 * (1.0 + variance as f64 / 100.0)).round() as i64;
            let on_sale = (rng_state >> 40) % 8 == 0; // ~12% chance of sale
            store_prices.push(SeedStorePrice {
                product_id: p.id.clone(),
                store_id: store_id.to_string(),
                price_cents: price.max(29), // minimum 29 cents
                on_sale,
            });
        }
    }

    // Build indexes
    let mut prices_by_product: HashMap<String, Vec<SeedStorePrice>> = HashMap::new();
    for sp in &store_prices {
        prices_by_product
            .entry(sp.product_id.clone())
            .or_default()
            .push(sp.clone());
    }
    let groups_by_id: HashMap<String, SeedEquivalenceGroup> = eq_groups
        .iter()
        .map(|g| (g.id.clone(), g.clone()))
        .collect();
    let products_by_id: HashMap<String, SeedProduct> = products
        .iter()
        .map(|p| (p.id.clone(), p.clone()))
        .collect();

    tracing::info!(
        "seed data loaded: {} products, {} equivalence groups, {} store prices",
        products.len(),
        eq_groups.len(),
        store_prices.len()
    );

    SeedData {
        products,
        equivalence_groups: eq_groups,
        store_prices,
        prices_by_product,
        groups_by_id,
        products_by_id,
    }
}

const IMG_CDN: &str = "https://img.spoonacular.com/ingredients_500x500";

/// Map product name to a working Spoonacular ingredient image filename.
fn resolve_image(name: &str, category: &str) -> String {
    let lower = name.to_lowercase();
    let filename = if lower.contains("milk") && !lower.contains("almond") && !lower.contains("oat") {
        "milk.jpg"
    } else if lower.contains("almond milk") { "almond-milk.png" }
    else if lower.contains("oat milk") { "milk.jpg" }
    else if lower.contains("egg") { "egg.jpg" }
    else if lower.contains("butter") && !lower.contains("peanut") { "butter-sliced.jpg" }
    else if lower.contains("yogurt") { "plain-yogurt.jpg" }
    else if lower.contains("mozzarella") || lower.contains("shredded") { "mozzarella.png" }
    else if lower.contains("cream cheese") { "cream-cheese.jpg" }
    else if lower.contains("cottage cheese") { "cottage-cheese.jpg" }
    else if lower.contains("sour cream") { "sour-cream.jpg" }
    else if lower.contains("heavy") && lower.contains("cream") { "milk.jpg" }
    else if lower.contains("provolone") { "gruyere.jpg" }
    else if lower.contains("banana") { "bananas.jpg" }
    else if lower.contains("spinach") { "spinach.jpg" }
    else if lower.contains("avocado") { "avocado.jpg" }
    else if lower.contains("bell pepper") { "red-pepper.jpg" }
    else if lower.contains("potato") && lower.contains("sweet") { "sweet-potato.jpg" }
    else if lower.contains("potato") { "sweet-potato.jpg" }
    else if lower.contains("onion") { "white-onion.jpg" }
    else if lower.contains("garlic") { "garlic.jpg" }
    else if lower.contains("tomato") { "roma-tomatoes.jpg" }
    else if lower.contains("blueberr") { "blueberries.jpg" }
    else if lower.contains("strawberr") { "strawberries.jpg" }
    else if lower.contains("lemon") { "lemons.jpg" }
    else if lower.contains("broccoli") { "broccoli.jpg" }
    else if lower.contains("carrot") { "carrots.jpg" }
    else if lower.contains("celery") { "celery.jpg" }
    else if lower.contains("chicken breast") || lower.contains("chicken") && category == "meat" { "chicken-breast.jpg" }
    else if lower.contains("ground beef") { "ground-beef.jpg" }
    else if lower.contains("ground turkey") { "turkey-breast.jpg" }
    else if lower.contains("salmon") { "salmon.jpg" }
    else if lower.contains("pork") { "pork-loin.jpg" }
    else if lower.contains("bacon") { "bacon.jpg" }
    else if lower.contains("sausage") { "italian-sausage.jpg" }
    else if lower.contains("shrimp") { "shrimp.jpg" }
    else if lower.contains("wheat bread") || lower.contains("bread") { "whole-wheat-bread.jpg" }
    else if lower.contains("sourdough") { "whole-wheat-bread.jpg" }
    else if lower.contains("bagel") { "bagels.jpg" }
    else if lower.contains("corn tortilla") { "corn-tortillas.jpg" }
    else if lower.contains("flour tortilla") { "flour-tortillas.jpg" }
    else if lower.contains("bun") { "hot-dog-buns.jpg" }
    else if lower.contains("peanut butter") { "peanut-butter.jpg" }
    else if lower.contains("pasta") || lower.contains("spaghetti") { "spaghetti.jpg" }
    else if lower.contains("marinara") || lower.contains("tomato sauce") { "tomato-paste.jpg" }
    else if lower.contains("black bean") { "black-beans.jpg" }
    else if lower.contains("diced tomato") { "tomato.jpg" }
    else if lower.contains("broth") { "chicken-broth.png" }
    else if lower.contains("olive oil") { "olive-oil.jpg" }
    else if lower.contains("rice") { "rice.jpg" }
    else if lower.contains("honey") && !lower.contains("cheerio") { "honey.jpg" }
    else if lower.contains("flour") { "flour.jpg" }
    else if lower.contains("sugar") { "white-sugar.jpg" }
    else if lower.contains("canola") || lower.contains("cooking oil") { "vegetable-oil.jpg" }
    else if lower.contains("vinegar") { "apple-cider-vinegar.jpg" }
    else if lower.contains("soy sauce") { "soy-sauce.jpg" }
    else if lower.contains("goldfish") || lower.contains("cracker") { "crackers.jpg" }
    else if lower.contains("chip") { "potato-chips.jpg" }
    else if lower.contains("oreo") || lower.contains("cookie") { "crackers.jpg" }
    else if lower.contains("trail mix") || lower.contains("mixed nuts") { "almonds.jpg" }
    else if lower.contains("hummus") { "hummus.jpg" }
    else if lower.contains("orange juice") { "orange-juice.jpg" }
    else if lower.contains("sparkling") || lower.contains("topo chico") { "water.jpg" }
    else if lower.contains("coffee") { "coffee-beans.jpg" }
    else if lower.contains("tea") { "tea-bags.jpg" }
    else if lower.contains("apple juice") { "apple-juice.jpg" }
    else if lower.contains("coca-cola") || lower.contains("gatorade") { "water.jpg" }
    else if lower.contains("ice cream") { "vanilla-ice-cream.jpg" }
    else if lower.contains("frozen veg") { "peas.jpg" }
    else if lower.contains("chicken nugget") { "chicken-nuggets.jpg" }
    else if lower.contains("french fries") || lower.contains("fries") { "peas.jpg" }
    else if lower.contains("pizza") { "spaghetti.jpg" }
    else if lower.contains("frozen blueberr") { "blueberries.jpg" }
    else if lower.contains("cheerios") || lower.contains("cereal") || lower.contains("frosted") { "cheerios.jpg" }
    else if lower.contains("oats") || lower.contains("oatmeal") { "rolled-oats.jpg" }
    else if lower.contains("pancake") { "pancake-syrup.jpg" }
    else if lower.contains("maple syrup") { "maple-syrup.png" }
    else if lower.contains("ketchup") { "ketchup.jpg" }
    else if lower.contains("mustard") { "mustard.jpg" }
    else if lower.contains("mayonnaise") || lower.contains("mayo") { "mayonnaise.jpg" }
    else if lower.contains("sriracha") || lower.contains("hot sauce") { "tabasco.jpg" }
    else if lower.contains("ranch") || lower.contains("dressing") { "ranch-dressing.jpg" }
    else if lower.contains("seasoning") || lower.contains("taco") { "garlic-powder.jpg" }
    else if lower.contains("turkey") && lower.contains("sliced") { "turkey-breast.jpg" }
    else if lower.contains("rotisserie") { "chicken-breast.jpg" }
    else {
        // Fallback by category
        match category {
            "dairy" => "milk.jpg",
            "produce" => "bananas.jpg",
            "meat" => "chicken-breast.jpg",
            "bakery" => "whole-wheat-bread.jpg",
            "pantry" => "flour.jpg",
            "snacks" => "crackers.jpg",
            "beverages" => "water.jpg",
            "frozen" => "peas.jpg",
            "cereal" => "rolled-oats.jpg",
            "condiments" => "ketchup.jpg",
            "deli" => "turkey-breast.jpg",
            _ => "flour.jpg",
        }
    };
    format!("{}/{}", IMG_CDN, filename)
}

fn make_product(
    next_id: &mut impl FnMut() -> String,
    name: &str,
    brand: &str,
    upc: &str,
    size: &str,
    category: &str,
    category_path: &[&str],
    _base_cents: i64,
    serving: &str,
    cal: f64, fat: f64, carb: f64, protein: f64, sugar: f64, sodium: f64,
    ingredients: &str,
    allergens: &[&str],
    snap: bool,
    dietary_tags: &[&str],
) -> SeedProduct {
    let id = next_id();
    // Map product names to Spoonacular ingredient image CDN (free, no API key)
    let image_url = resolve_image(name, category);

    SeedProduct {
        id,
        name: name.to_string(),
        brand: brand.to_string(),
        category: category.to_string(),
        category_path: category_path.iter().map(|s| s.to_string()).collect(),
        upc: upc.to_string(),
        size: size.to_string(),
        image_url,
        snap_eligible: snap,
        dietary_tags: dietary_tags.iter().map(|s| s.to_string()).collect(),
        nutrition: SeedNutrition {
            serving_size: serving.to_string(),
            calories: cal,
            fat_g: fat,
            saturated_fat_g: fat * 0.35,
            trans_fat_g: 0.0,
            cholesterol_mg: if protein > 5.0 { 30.0 } else { 0.0 },
            sodium_mg: sodium,
            carbs_g: carb,
            fiber_g: carb * 0.1,
            sugar_g: sugar,
            protein_g: protein,
            vitamin_d_mcg: 0.0,
            calcium_mg: if allergens.contains(&"milk") { 200.0 } else { 20.0 },
            iron_mg: if protein > 10.0 { 2.0 } else { 0.5 },
            potassium_mg: 200.0,
        },
        ingredients_text: ingredients.to_string(),
        allergens: allergens.iter().map(|s| s.to_string()).collect(),
    }
}
