// ╔══════════════════════════════════════════════════════════════════════╗
// ║  HACKTHECART — TARGET COMPLETE SCRAPER                              ║
// ║  Store: 2868 (Grand Parkway 99, Richmond TX)                       ║
// ║  API: Redsky plp_search_v2 + pdp_client_v1                         ║
// ║  Strategy: 370+ search terms → batch 20 → PDP enrichment           ║
// ╚══════════════════════════════════════════════════════════════════════╝

@legal(
    basis: .public_data,
    purpose: "grocery price comparison for consumers — public product catalog",
    personal_data: false,
    jurisdiction: [.us],
    robots_txt: .respect,
    rate_limit: 5.per_second
)
@stealth(profile: .chrome_windows, evasions: .all)
fn main() {
    print("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━")
    print("  TARGET COMPLETE SCRAPER")
    print("  Store: 2868 (Grand Parkway 99, Richmond TX)")
    print("  API: Redsky plp_search_v2 + pdp_client_v1")
    print("  Batch size: 20 concurrent requests")
    print("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━")
    print("")

    let api_key = "ff457966e64d5e877fdbad070f276d18ecec4a01"
    let store_id = "2868"
    let base_url = "https://redsky.target.com/redsky_aggregations/v1/web/plp_search_v2"
    let pdp_base = "https://redsky.target.com/redsky_aggregations/v1/web/pdp_client_v1"
    let out_dir = "hackthecart/pipeline_data/target"
    let batch_size = 20

    // ══════════════════════════════════════════════════════════════════
    //  PHASE 1: BUILD 370+ SEARCH TERMS DYNAMICALLY
    // ══════════════════════════════════════════════════════════════════

    var all_terms = []

    // ── Group 1: Single letters (a-z) = 26 terms ──────────────────
    var letters = [
        "a", "b", "c", "d", "e", "f", "g", "h", "i", "j",
        "k", "l", "m", "n", "o", "p", "q", "r", "s", "t",
        "u", "v", "w", "x", "y", "z"
    ]
    for letter in letters {
        all_terms.push(letter)
    }

    // ── Group 2: Two-letter combos (150 terms) ────────────────────
    // Use common starting consonants + all vowels, plus high-value pairs
    var starters = [
        "a", "b", "c", "d", "e", "f", "g", "h", "i", "j",
        "k", "l", "m", "n", "o", "p", "r", "s", "t", "u",
        "v", "w", "y", "z"
    ]
    var vowels = ["a", "e", "i", "o", "u"]
    for s in starters {
        for v in vowels {
            all_terms.push(s + v)
        }
    }
    // High-value consonant pairs
    var pairs = [
        "bl", "br", "ch", "cl", "cr", "dr", "fl", "fr", "gl", "gr",
        "pl", "pr", "sc", "sh", "sk", "sl", "sm", "sn", "sp", "st",
        "sw", "th", "tr", "tw", "wh", "wr", "qu", "ph", "kn", "gn"
    ]
    for p in pairs {
        all_terms.push(p)
    }

    // ── Group 3: Core grocery terms (200+ terms) ──────────────────
    var grocery_terms = [
        // Dairy & Eggs
        "milk", "cheese", "yogurt", "butter", "eggs", "cream cheese",
        "sour cream", "cottage cheese", "heavy cream", "half and half",
        "almond milk", "oat milk", "whipped cream", "string cheese",
        "shredded cheese", "cream", "eggnog", "buttermilk",

        // Meat & Poultry
        "chicken", "beef", "pork", "turkey", "bacon", "sausage",
        "ground beef", "chicken breast", "steak", "ham", "hot dogs",
        "lunch meat", "deli meat", "ground turkey", "ribs", "roast",
        "lamb", "brisket", "meatballs", "pepperoni", "salami",

        // Seafood
        "shrimp", "salmon", "tuna", "tilapia", "crab", "lobster",
        "fish", "cod", "catfish", "fish sticks",

        // Produce
        "apple", "banana", "orange", "strawberry", "blueberry",
        "grape", "watermelon", "lemon", "lime", "avocado",
        "tomato", "potato", "onion", "garlic", "lettuce",
        "spinach", "broccoli", "carrot", "celery", "cucumber",
        "pepper", "mushroom", "corn", "green beans", "asparagus",
        "sweet potato", "zucchini", "cauliflower", "cabbage", "kale",
        "cilantro", "jalapeno", "ginger", "basil", "mango",
        "pineapple", "peach", "pear", "cherry", "raspberry",
        "blackberry", "cantaloupe", "honeydew",

        // Bread & Bakery
        "bread", "tortilla", "bagel", "muffin", "croissant",
        "buns", "rolls", "english muffin", "pita", "naan",
        "sourdough", "wheat bread", "white bread", "cake",
        "donuts", "pie", "cookies", "brownies",

        // Pantry & Dry Goods
        "rice", "pasta", "cereal", "oatmeal", "flour",
        "sugar", "salt", "pepper spice", "olive oil", "vegetable oil",
        "cooking spray", "vinegar", "soy sauce", "hot sauce",
        "ketchup", "mustard", "mayonnaise", "salsa", "bbq sauce",
        "peanut butter", "jelly", "honey", "syrup", "nutella",
        "canned tomatoes", "canned beans", "canned corn", "canned soup",
        "chicken broth", "tomato sauce", "tomato paste", "coconut milk",
        "beans", "lentils", "quinoa", "couscous",

        // Snacks
        "chips", "crackers", "pretzels", "popcorn", "nuts",
        "trail mix", "granola bars", "fruit snacks", "jerky",
        "goldfish", "cheez-it", "doritos", "lays", "ruffles",
        "tortilla chips", "salsa chips", "rice cakes",

        // Frozen
        "frozen pizza", "ice cream", "frozen vegetables", "frozen fruit",
        "frozen chicken", "frozen shrimp", "frozen waffles", "popsicles",
        "frozen meals", "frozen burritos", "frozen fries", "frozen fish",
        "gelato", "sorbet", "frozen breakfast",

        // Beverages
        "water", "soda", "juice", "coffee", "tea",
        "sparkling water", "energy drink", "sports drink", "lemonade",
        "apple juice", "orange juice", "coconut water", "kombucha",
        "creamer", "k-cups", "cold brew", "iced tea",

        // Breakfast
        "pancake mix", "waffle mix", "granola", "protein bar",
        "breakfast sausage", "hashbrowns",

        // Condiments & Spices
        "ranch", "italian dressing", "caesar dressing", "balsamic",
        "sriracha", "teriyaki", "worcestershire", "cayenne",
        "cinnamon", "cumin", "paprika", "oregano", "chili powder",
        "garlic powder", "onion powder", "black pepper", "seasoning",
        "taco seasoning", "italian seasoning",

        // Baby & Kids
        "baby food", "baby formula", "diapers", "baby wipes",
        "kids snacks", "juice boxes", "lunchables",

        // Household
        "paper towels", "toilet paper", "napkins", "trash bags",
        "aluminum foil", "plastic wrap", "ziploc bags", "paper plates",
        "dish soap", "laundry detergent", "bleach", "cleaning spray",
        "sponge", "dryer sheets",

        // Personal Care
        "shampoo", "conditioner", "body wash", "soap", "toothpaste",
        "toothbrush", "deodorant", "lotion", "sunscreen", "razors",
        "floss", "mouthwash",

        // Pet
        "dog food", "cat food", "cat litter", "dog treats",
        "pet food",

        // Health
        "vitamins", "ibuprofen", "tylenol", "allergy medicine",
        "bandages", "first aid",

        // Brands & Store Brands
        "good gather", "market pantry", "favorite day", "up and up",
        "kindfull", "threshold", "smartly",
        "coca cola", "pepsi", "gatorade", "nestle", "kraft",
        "general mills", "kelloggs", "frito lay", "nabisco",
        "oscar mayer", "tyson", "perdue", "hormel",
        "organic", "gluten free", "vegan", "keto", "sugar free",
        "plant based", "non gmo", "whole grain", "low sodium",
        "high protein"
    ]
    for term in grocery_terms {
        all_terms.push(term)
    }

    print("  Total search terms generated: {all_terms.len()}")
    print("")

    // ══════════════════════════════════════════════════════════════════
    //  PHASE 2: BUILD SEARCH URLs
    // ══════════════════════════════════════════════════════════════════

    var search_urls = []
    var term_idx = 0
    for term in all_terms {
        let url = base_url + "?key=" + api_key + "&channel=WEB&count=24&store_id=" + store_id + "&pricing_store_id=" + store_id + "&default_purchasability_filter=true&visitor_id=pipeline_" + term_idx.to_string() + "&keyword=" + term + "&page=%2Fs%2F" + term + "&offset=0"
        search_urls.push(url)
        term_idx = term_idx + 1
    }

    print("  Built {search_urls.len()} search URLs")
    print("")

    // ══════════════════════════════════════════════════════════════════
    //  PHASE 3: FIRE SEARCH QUERIES IN BATCHES OF 20
    // ══════════════════════════════════════════════════════════════════

    print("  PHASE 3: Firing search queries in batches of {batch_size}...")

    var all_tcins = []
    var total_search_ok = 0
    var total_search_fail = 0
    var total_products_found = 0
    var batch_num = 0
    var offset = 0

    while offset < search_urls.len() {
        // Build this batch
        var batch = []
        var j = 0
        while j < batch_size {
            let idx = offset + j
            if idx < search_urls.len() {
                batch.push(search_urls[idx])
            }
            j = j + 1
        }

        batch_num = batch_num + 1
        print("    Batch {batch_num}: firing {batch.len()} requests (offset {offset})...")

        let results = stealth_fetch_all(batch)

        // Process results and extract TCINs
        var batch_ok = 0
        var batch_products = 0
        var batch_data = []

        for r in results {
            if r.status == 200 {
                batch_ok = batch_ok + 1
                let parsed = json.parse(r.body)

                // Extract product TCINs from search results
                // Redsky response: data.search.products[].tcin
                if parsed != nil {
                    batch_data.push(parsed)

                    // Walk the products array if present
                    let products = parsed["data"]["search"]["products"]
                    if products != nil {
                        var pi = 0
                        while pi < products.len() {
                            let product = products[pi]
                            let tcin = product["tcin"]
                            if tcin != nil {
                                all_tcins.push(tcin)
                                batch_products = batch_products + 1
                            }
                            pi = pi + 1
                        }
                    }
                }
            } else {
                total_search_fail = total_search_fail + 1
            }
        }

        total_search_ok = total_search_ok + batch_ok
        total_products_found = total_products_found + batch_products

        // Save batch results to disk
        let batch_file = out_dir + "/search_batch_" + batch_num.to_string() + ".json"
        write_file(batch_file, json.stringify(batch_data))

        print("      OK: {batch_ok}/{batch.len()}, products found: {batch_products}")

        offset = offset + batch_size
    }

    print("")
    print("  Search phase complete:")
    print("    Total queries:  {total_search_ok} OK / {total_search_fail} failed")
    print("    Total TCINs:    {all_tcins.len()} (before dedup)")

    // ══════════════════════════════════════════════════════════════════
    //  PHASE 4: DEDUPLICATE TCINs
    // ══════════════════════════════════════════════════════════════════

    var seen_tcins = []
    var unique_tcins = []
    for tcin in all_tcins {
        var found = false
        for s in seen_tcins {
            if s == tcin {
                found = true
            }
        }
        if found == false {
            seen_tcins.push(tcin)
            unique_tcins.push(tcin)
        }
    }

    print("    Unique TCINs:   {unique_tcins.len()} (after dedup)")
    print("")

    // Save TCIN manifest
    write_file(out_dir + "/tcin_manifest.json", json.stringify(unique_tcins))

    // ══════════════════════════════════════════════════════════════════
    //  PHASE 5: PAGINATE — FETCH ADDITIONAL PAGES FOR LARGE RESULT SETS
    // ══════════════════════════════════════════════════════════════════

    print("  PHASE 5: Pagination sweep (offsets 24, 48, 72 for high-yield terms)...")

    // Identify terms that likely have more than 24 results by checking
    // if any search returned exactly 24 products (max per page = more exist)
    // For thoroughness, paginate ALL terms through offset 72 (4 pages each)
    var pagination_urls = []
    var page_offsets = [24, 48, 72]

    term_idx = 0
    for term in all_terms {
        for pg_offset in page_offsets {
            let url = base_url + "?key=" + api_key + "&channel=WEB&count=24&store_id=" + store_id + "&pricing_store_id=" + store_id + "&default_purchasability_filter=true&visitor_id=pipeline_pg_" + term_idx.to_string() + "&keyword=" + term + "&page=%2Fs%2F" + term + "&offset=" + pg_offset.to_string()
            pagination_urls.push(url)
        }
        term_idx = term_idx + 1
    }

    print("    Built {pagination_urls.len()} pagination URLs (3 extra pages per term)")

    // Fire pagination in batches of 20
    var pg_offset_idx = 0
    var pg_batch_num = 0
    var pg_new_tcins = 0

    while pg_offset_idx < pagination_urls.len() {
        var pg_batch = []
        var pj = 0
        while pj < batch_size {
            let pidx = pg_offset_idx + pj
            if pidx < pagination_urls.len() {
                pg_batch.push(pagination_urls[pidx])
            }
            pj = pj + 1
        }

        pg_batch_num = pg_batch_num + 1

        // Only print every 10th batch to avoid noise
        var should_print = false
        var mod_check = pg_batch_num
        while mod_check >= 10 {
            mod_check = mod_check - 10
        }
        if mod_check == 0 {
            should_print = true
        }
        if pg_batch_num == 1 {
            should_print = true
        }

        if should_print {
            print("    Pagination batch {pg_batch_num}: offset {pg_offset_idx}...")
        }

        let pg_results = stealth_fetch_all(pg_batch)

        var pg_batch_data = []
        for r in pg_results {
            if r.status == 200 {
                let parsed = json.parse(r.body)
                if parsed != nil {
                    pg_batch_data.push(parsed)
                    let products = parsed["data"]["search"]["products"]
                    if products != nil {
                        var pi = 0
                        while pi < products.len() {
                            let product = products[pi]
                            let tcin = product["tcin"]
                            if tcin != nil {
                                // Check if already seen
                                var already = false
                                for s in seen_tcins {
                                    if s == tcin {
                                        already = true
                                    }
                                }
                                if already == false {
                                    seen_tcins.push(tcin)
                                    unique_tcins.push(tcin)
                                    pg_new_tcins = pg_new_tcins + 1
                                }
                            }
                            pi = pi + 1
                        }
                    }
                }
            }
        }

        // Save pagination batch
        let pg_file = out_dir + "/search_pagination_batch_" + pg_batch_num.to_string() + ".json"
        write_file(pg_file, json.stringify(pg_batch_data))

        pg_offset_idx = pg_offset_idx + batch_size
    }

    print("    Pagination complete: {pg_new_tcins} new TCINs discovered")
    print("    Total unique TCINs: {unique_tcins.len()}")
    print("")

    // Update manifest with all TCINs
    write_file(out_dir + "/tcin_manifest.json", json.stringify(unique_tcins))

    // ══════════════════════════════════════════════════════════════════
    //  PHASE 6: BUILD PDP DETAIL URLs FOR ALL TCINs
    // ══════════════════════════════════════════════════════════════════

    print("  PHASE 6: Building PDP detail URLs for {unique_tcins.len()} products...")

    var pdp_urls = []
    for tcin in unique_tcins {
        let url = pdp_base + "?key=" + api_key + "&tcin=" + tcin + "&store_id=" + store_id + "&pricing_store_id=" + store_id + "&has_financing_options=false&channel=WEB"
        pdp_urls.push(url)
    }

    print("    Built {pdp_urls.len()} PDP URLs")
    print("")

    // ══════════════════════════════════════════════════════════════════
    //  PHASE 7: FIRE PDP REQUESTS IN BATCHES OF 20
    // ══════════════════════════════════════════════════════════════════

    print("  PHASE 7: Fetching product details in batches of {batch_size}...")

    var all_products = []
    var pdp_ok = 0
    var pdp_fail = 0
    var pdp_batch_num = 0
    var pdp_offset = 0

    while pdp_offset < pdp_urls.len() {
        var pdp_batch = []
        var dj = 0
        while dj < batch_size {
            let didx = pdp_offset + dj
            if didx < pdp_urls.len() {
                pdp_batch.push(pdp_urls[didx])
            }
            dj = dj + 1
        }

        pdp_batch_num = pdp_batch_num + 1

        // Print every 5th batch
        var pdp_should_print = false
        var pdp_mod = pdp_batch_num
        while pdp_mod >= 5 {
            pdp_mod = pdp_mod - 5
        }
        if pdp_mod == 0 {
            pdp_should_print = true
        }
        if pdp_batch_num == 1 {
            pdp_should_print = true
        }

        if pdp_should_print {
            print("    PDP batch {pdp_batch_num}: {pdp_batch.len()} requests (offset {pdp_offset})...")
        }

        let pdp_results = stealth_fetch_all(pdp_batch)

        var batch_products = []

        for r in pdp_results {
            if r.status == 200 {
                pdp_ok = pdp_ok + 1
                let parsed = json.parse(r.body)
                if parsed != nil {
                    // Extract product data from PDP response
                    // Structure: data.product.{item, price, ratings}
                    let product_data = parsed["data"]["product"]
                    if product_data != nil {
                        let item = product_data["item"]
                        let price = product_data["price"]
                        let ratings = product_data["ratings_and_reviews"]

                        var enriched = {}
                        enriched["tcin"] = product_data["tcin"]

                        // Item details
                        if item != nil {
                            enriched["title"] = item["product_description"]["title"]
                            enriched["upc"] = item["primary_barcode"]
                            enriched["dpci"] = item["dpci"]
                            enriched["brand"] = item["product_description"]["bullet_descriptions"]
                            enriched["description"] = item["product_description"]["downstream_description"]
                            enriched["category"] = item["product_classification"]["product_type_name"]
                            enriched["department"] = item["product_classification"]["merchandise_type_attributes"]

                            // Images
                            let images = item["enrichment"]["images"]
                            if images != nil {
                                enriched["image_url"] = images["primary_image_url"]
                                enriched["alt_images"] = images["alternate_image_urls"]
                            }

                            // Nutrition facts if available
                            let nutrition = item["product_description"]["soft_bullets"]
                            if nutrition != nil {
                                enriched["nutrition_bullets"] = nutrition["bullets"]
                            }

                            // Package dimensions
                            let pkg = item["package_dimensions"]
                            if pkg != nil {
                                enriched["weight"] = pkg["weight"]
                                enriched["weight_unit"] = pkg["weight_unit_of_measure"]
                            }
                        }

                        // Price details
                        if price != nil {
                            enriched["price"] = price["formatted_current_price"]
                            enriched["price_raw"] = price["current_retail"]
                            enriched["reg_price"] = price["reg_retail"]
                            enriched["promo"] = price["save_message"]
                            enriched["price_per_unit"] = price["formatted_comparison_price"]
                            enriched["snap_eligible"] = price["is_snap_eligible"]
                        }

                        // Ratings
                        if ratings != nil {
                            let stats = ratings["statistics"]
                            if stats != nil {
                                enriched["rating"] = stats["rating"]["average"]
                                enriched["review_count"] = stats["rating"]["count"]
                            }
                        }

                        // Fulfillment / availability
                        let fulfillment = product_data["fulfillment"]
                        if fulfillment != nil {
                            enriched["in_store"] = fulfillment["is_in_store_only"]
                            enriched["shipping"] = fulfillment["shipping_options"]
                        }

                        // Store metadata
                        enriched["store_id"] = store_id
                        enriched["chain"] = "target"
                        enriched["scraped_at"] = timestamp()

                        batch_products.push(enriched)
                        all_products.push(enriched)
                    }
                }
            } else {
                pdp_fail = pdp_fail + 1
            }
        }

        // Save PDP batch to disk
        let pdp_file = out_dir + "/pdp_batch_" + pdp_batch_num.to_string() + ".json"
        write_file(pdp_file, json.stringify(batch_products))

        pdp_offset = pdp_offset + batch_size
    }

    print("")
    print("  PDP phase complete:")
    print("    Successful:  {pdp_ok}")
    print("    Failed:      {pdp_fail}")
    print("    Products:    {all_products.len()}")
    print("")

    // ══════════════════════════════════════════════════════════════════
    //  PHASE 8: SAVE FINAL CONSOLIDATED OUTPUT
    // ══════════════════════════════════════════════════════════════════

    print("  PHASE 8: Saving consolidated product data...")

    // Save all products as single JSON file
    write_file(out_dir + "/all_products.json", json.stringify(all_products))

    // Save summary stats
    var summary = {}
    summary["chain"] = "target"
    summary["store_id"] = store_id
    summary["store_name"] = "Grand Parkway 99, Richmond TX"
    summary["total_search_terms"] = all_terms.len()
    summary["total_search_queries"] = search_urls.len() + pagination_urls.len()
    summary["unique_tcins"] = unique_tcins.len()
    summary["products_enriched"] = all_products.len()
    summary["pdp_ok"] = pdp_ok
    summary["pdp_fail"] = pdp_fail
    summary["scraped_at"] = timestamp()

    write_file(out_dir + "/scrape_summary.json", json.stringify(summary))

    print("    Saved: {out_dir}/all_products.json ({all_products.len()} products)")
    print("    Saved: {out_dir}/scrape_summary.json")
    print("    Saved: {out_dir}/tcin_manifest.json ({unique_tcins.len()} TCINs)")
    print("")

    // ══════════════════════════════════════════════════════════════════
    //  FINAL REPORT
    // ══════════════════════════════════════════════════════════════════

    print("╔══════════════════════════════════════════════════════════════╗")
    print("║  TARGET SCRAPE COMPLETE                                     ║")
    print("╠══════════════════════════════════════════════════════════════╣")
    print("║  Search terms:     {all_terms.len()}")
    print("║  Search queries:   {search_urls.len()} initial + {pagination_urls.len()} pagination")
    print("║  Unique TCINs:     {unique_tcins.len()}")
    print("║  Products saved:   {all_products.len()}")
    print("║  PDP success rate: {pdp_ok}/{pdp_urls.len()}")
    print("║  Output dir:       {out_dir}/")
    print("╚══════════════════════════════════════════════════════════════╝")
}
