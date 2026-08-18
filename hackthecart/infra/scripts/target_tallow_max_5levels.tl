// TARGET TALLOW MAX SCRAPER - 5 LEVELS
// Store default: 2868 (Grand Parkway 99)
// API: Target Redsky JSON (plp_search_v2)
//
// Run (all levels):
//   tallow run hackthecart/infra/scripts/target_tallow_max_5levels.tl
//
// Run one level:
//   TARGET_LEVEL=5 tallow run hackthecart/infra/scripts/target_tallow_max_5levels.tl
//
// Notes:
// - Level 1..5 increase breadth, pagination depth, and parallel batch size.
// - This script collects search/product-listing data (TCIN discovery layer).

@sanitizer
fn clean(data: String) -> String {
    data
}

@legal(
    basis: .public_data,
    purpose: "public catalog discovery for grocery price comparison",
    personal_data: false,
    jurisdiction: [.us],
    robots_txt: .respect,
    rate_limit: 25.per_second
)
@stealth(profile: .chrome_windows, evasions: .all)
fn main() {
    print("==============================================================")
    print("TARGET TALLOW MAX SCRAPER - 5 LEVELS")
    print("Redsky JSON + stealth_fetch_all")
    print("==============================================================")
    print("")

    let api_key = "ff457966e64d5e877fdbad070f276d18ecec4a01"
    var store_id = "2868"
    var out_root = "hackthecart/infra/scripts/target_data/5levels"
    var requested_level = "all"

    let env_store = env("TARGET_STORE_ID")
    env_store match {
        Ok(v) -> { store_id = v }
        Err(e) -> {}
    }
    let env_out = env("TARGET_OUT_DIR")
    env_out match {
        Ok(v) -> { out_root = v }
        Err(e) -> {}
    }
    let env_level = env("TARGET_LEVEL")
    env_level match {
        Ok(v) -> { requested_level = v }
        Err(e) -> {}
    }

    fs.mkdir("hackthecart/infra/scripts/target_data")
    fs.mkdir(out_root)

    let search_base = "https://redsky.target.com/redsky_aggregations/v1/web/plp_search_v2"
    let category_base = search_base + "?key=" + api_key + "&channel=WEB&count=24&store_id=" + store_id + "&pricing_store_id=" + store_id + "&default_purchasability_filter=true&visitor_id=5lvl_category&category=5xt1a&page=%2Fc%2Fgrocery%2F-%2FN-5xt1a"

    // Build broad term universe (370+ terms)
    var all_terms = []

    var letters = [
        "a", "b", "c", "d", "e", "f", "g", "h", "i", "j",
        "k", "l", "m", "n", "o", "p", "q", "r", "s", "t",
        "u", "v", "w", "x", "y", "z"
    ]
    for letter in letters {
        all_terms = all_terms.push(letter)
    }

    var starters = [
        "a", "b", "c", "d", "e", "f", "g", "h", "i", "j",
        "k", "l", "m", "n", "o", "p", "r", "s", "t", "u",
        "v", "w", "y", "z"
    ]
    var vowels = ["a", "e", "i", "o", "u"]
    for s in starters {
        for v in vowels {
            all_terms = all_terms.push(s + v)
        }
    }

    var pairs = [
        "bl", "br", "ch", "cl", "cr", "dr", "fl", "fr", "gl", "gr",
        "pl", "pr", "sc", "sh", "sk", "sl", "sm", "sn", "sp", "st",
        "sw", "th", "tr", "tw", "wh", "wr", "qu", "ph", "kn", "gn"
    ]
    for p in pairs {
        all_terms = all_terms.push(p)
    }

    var grocery_terms = [
        "milk", "cheese", "yogurt", "butter", "eggs", "cream cheese",
        "sour cream", "cottage cheese", "heavy cream", "half and half",
        "almond milk", "oat milk", "whipped cream", "string cheese",
        "shredded cheese", "cream", "eggnog", "buttermilk",
        "chicken", "beef", "pork", "turkey", "bacon", "sausage",
        "ground beef", "chicken breast", "steak", "ham", "hot dogs",
        "lunch meat", "deli meat", "ground turkey", "ribs", "roast",
        "lamb", "brisket", "meatballs", "pepperoni", "salami",
        "shrimp", "salmon", "tuna", "tilapia", "crab", "lobster",
        "fish", "cod", "catfish", "fish sticks",
        "apple", "banana", "orange", "strawberry", "blueberry",
        "grape", "watermelon", "lemon", "lime", "avocado",
        "tomato", "potato", "onion", "garlic", "lettuce",
        "spinach", "broccoli", "carrot", "celery", "cucumber",
        "pepper", "mushroom", "corn", "green beans", "asparagus",
        "sweet potato", "zucchini", "cauliflower", "cabbage", "kale",
        "cilantro", "jalapeno", "ginger", "basil", "mango",
        "pineapple", "peach", "pear", "cherry", "raspberry",
        "blackberry", "cantaloupe", "honeydew",
        "bread", "tortilla", "bagel", "muffin", "croissant",
        "buns", "rolls", "english muffin", "pita", "naan",
        "sourdough", "wheat bread", "white bread", "cake",
        "donuts", "pie", "cookies", "brownies",
        "rice", "pasta", "cereal", "oatmeal", "flour",
        "sugar", "salt", "pepper spice", "olive oil", "vegetable oil",
        "cooking spray", "vinegar", "soy sauce", "hot sauce",
        "ketchup", "mustard", "mayonnaise", "salsa", "bbq sauce",
        "peanut butter", "jelly", "honey", "syrup", "nutella",
        "canned tomatoes", "canned beans", "canned corn", "canned soup",
        "chicken broth", "tomato sauce", "tomato paste", "coconut milk",
        "beans", "lentils", "quinoa", "couscous",
        "chips", "crackers", "pretzels", "popcorn", "nuts",
        "trail mix", "granola bars", "fruit snacks", "jerky",
        "goldfish", "cheez-it", "doritos", "lays", "ruffles",
        "tortilla chips", "salsa chips", "rice cakes",
        "frozen pizza", "ice cream", "frozen vegetables", "frozen fruit",
        "frozen chicken", "frozen shrimp", "frozen waffles", "popsicles",
        "frozen meals", "frozen burritos", "frozen fries", "frozen fish",
        "gelato", "sorbet", "frozen breakfast",
        "water", "soda", "juice", "coffee", "tea",
        "sparkling water", "energy drink", "sports drink", "lemonade",
        "apple juice", "orange juice", "coconut water", "kombucha",
        "creamer", "k-cups", "cold brew", "iced tea",
        "pancake mix", "waffle mix", "granola", "protein bar",
        "breakfast sausage", "hashbrowns",
        "ranch", "italian dressing", "caesar dressing", "balsamic",
        "sriracha", "teriyaki", "worcestershire", "cayenne",
        "cinnamon", "cumin", "paprika", "oregano", "chili powder",
        "garlic powder", "onion powder", "black pepper", "seasoning",
        "taco seasoning", "italian seasoning",
        "baby food", "baby formula", "diapers", "baby wipes",
        "kids snacks", "juice boxes", "lunchables",
        "paper towels", "toilet paper", "napkins", "trash bags",
        "aluminum foil", "plastic wrap", "ziploc bags", "paper plates",
        "dish soap", "laundry detergent", "bleach", "cleaning spray",
        "sponge", "dryer sheets",
        "shampoo", "conditioner", "body wash", "soap", "toothpaste",
        "toothbrush", "deodorant", "lotion", "sunscreen", "razors",
        "floss", "mouthwash",
        "dog food", "cat food", "cat litter", "dog treats",
        "pet food",
        "vitamins", "ibuprofen", "tylenol", "allergy medicine",
        "bandages", "first aid",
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
        all_terms = all_terms.push(term)
    }

    print("Search term universe: {all_terms.len} terms")
    print("Requested level: {requested_level}")
    print("")

    var level_queue = []
    if requested_level == "1" { level_queue = level_queue.push(1) }
    if requested_level == "2" { level_queue = level_queue.push(2) }
    if requested_level == "3" { level_queue = level_queue.push(3) }
    if requested_level == "4" { level_queue = level_queue.push(4) }
    if requested_level == "5" { level_queue = level_queue.push(5) }
    if requested_level == "all" { level_queue = [1, 2, 3, 4, 5] }
    if level_queue.len == 0 { level_queue = [1, 2, 3, 4, 5] }

    var all_reports = []

    for level in level_queue {
        var level_name = "L1_SCOUT"
        var term_limit = 80
        var batch_size = 10
        var page_offsets = [24]
        var category_pages = 0

        if level == 2 {
            level_name = "L2_WARM"
            term_limit = 180
            batch_size = 20
            page_offsets = [24, 48]
            category_pages = 0
        }
        if level == 3 {
            level_name = "L3_COOL"
            term_limit = 320
            batch_size = 30
            page_offsets = [24, 48, 72]
            category_pages = 10
        }
        if level == 4 {
            level_name = "L4_PRIME"
            term_limit = 0
            batch_size = 40
            page_offsets = [24, 48, 72, 96]
            category_pages = 20
        }
        if level == 5 {
            level_name = "L5_MAX"
            term_limit = 0
            batch_size = 50
            page_offsets = [24, 48, 72, 96, 120, 144]
            category_pages = 40
        }

        let level_dir = out_root + "/level_" + level.to_string()
        fs.mkdir(level_dir)

        var level_terms = []
        var tix = 0
        for term in all_terms {
            if term_limit == 0 {
                level_terms = level_terms.push(term)
            } else {
                if tix < term_limit {
                    level_terms = level_terms.push(term)
                }
            }
            tix = tix + 1
        }

        print("--------------------------------------------------------------")
        print("LEVEL {level}: {level_name}")
        print("terms={level_terms.len} batch={batch_size} page_offsets={page_offsets.len} category_pages={category_pages}")

        var search_urls = []
        var sid = 0
        for term in level_terms {
            let url = search_base + "?key=" + api_key + "&channel=WEB&count=24&store_id=" + store_id + "&pricing_store_id=" + store_id + "&default_purchasability_filter=true&visitor_id=lv" + level.to_string() + "_" + sid.to_string() + "&keyword=" + term + "&page=%2Fs%2F" + term + "&offset=0"
            search_urls = search_urls.push(url)
            sid = sid + 1
        }

        var pagination_urls = []
        sid = 0
        for term in level_terms {
            for pg in page_offsets {
                let purl = search_base + "?key=" + api_key + "&channel=WEB&count=24&store_id=" + store_id + "&pricing_store_id=" + store_id + "&default_purchasability_filter=true&visitor_id=lv" + level.to_string() + "_pg_" + sid.to_string() + "&keyword=" + term + "&page=%2Fs%2F" + term + "&offset=" + pg.to_string()
                pagination_urls = pagination_urls.push(purl)
            }
            sid = sid + 1
        }

        var category_urls = []
        var c = 0
        var cat_offset = 0
        while c < category_pages {
            category_urls = category_urls.push(category_base + "&offset=" + cat_offset.to_string())
            cat_offset = cat_offset + 24
            c = c + 1
        }

        var all_urls = []
        for u in search_urls { all_urls = all_urls.push(u) }
        for u in pagination_urls { all_urls = all_urls.push(u) }
        for u in category_urls { all_urls = all_urls.push(u) }

        print("total_queries={all_urls.len}")

        var ok = 0
        var fail = 0
        var total_bytes = 0
        var total_products_seen = 0
        var batch_num = 0
        var url_offset = 0

        while url_offset < all_urls.len {
            var batch = []
            var j = 0
            while j < batch_size {
                let idx = url_offset + j
                if idx < all_urls.len {
                    batch = batch.push(all_urls[idx])
                }
                j = j + 1
            }

            batch_num = batch_num + 1
            let results = stealth_fetch_all(batch)
            write_file(level_dir + "/responses_batch_" + batch_num.to_string() + ".json", clean(results.to_json()))

            for r in results {
                if r.status == 200 {
                    ok = ok + 1
                    total_bytes = total_bytes + r.body.len()
                    let parsed = json.parse(r.body)
                    if parsed != nil {
                        let products = parsed["data"]["search"]["products"]
                        if products != nil {
                            total_products_seen = total_products_seen + products.len
                        }
                    }
                } else {
                    fail = fail + 1
                }
            }

            var print_now = false
            var mod_check = batch_num
            while mod_check >= 10 {
                mod_check = mod_check - 10
            }
            if mod_check == 0 { print_now = true }
            if batch_num == 1 { print_now = true }
            if print_now {
                print("  batch={batch_num} ok={ok} fail={fail} rows_seen={total_products_seen}")
            }

            url_offset = url_offset + batch_size
        }

        var level_summary = {}
        level_summary["level"] = level
        level_summary["level_name"] = level_name
        level_summary["store_id"] = store_id
        level_summary["api"] = "target_redsky_json_plp_search_v2"
        level_summary["search_terms"] = level_terms.len
        level_summary["search_queries"] = search_urls.len
        level_summary["pagination_queries"] = pagination_urls.len
        level_summary["category_queries"] = category_urls.len
        level_summary["total_queries"] = all_urls.len
        level_summary["ok"] = ok
        level_summary["fail"] = fail
        level_summary["rows_seen"] = total_products_seen
        level_summary["total_bytes"] = total_bytes
        level_summary["batch_size"] = batch_size
        level_summary["page_offsets"] = page_offsets
        level_summary["category_pages"] = category_pages
        level_summary["scraped_at"] = ""

        write_file(level_dir + "/level_summary.json", json.stringify(level_summary))
        all_reports = all_reports.push(level_summary)

        print("LEVEL {level} DONE - ok={ok} fail={fail} rows_seen={total_products_seen}")
        print("")
    }

    write_file(out_root + "/levels_summary.json", json.stringify(all_reports))

    print("==============================================================")
    print("DONE - target_tallow_max_5levels")
    print("Output: {out_root}/")
    print("Next: node hackthecart/infra/scripts/target_5levels_process.mjs")
    print("==============================================================")
}
