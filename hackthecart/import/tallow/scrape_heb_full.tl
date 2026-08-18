// scrape_heb_full.tl — Full H-E-B catalog scraper
// Uses Tallow stealth browser

@legal(
    basis:         .public_data,
    purpose:       "grocery price comparison — H-E-B shelf prices",
    personal_data: false,
    jurisdiction:  [.us],
    retain_for:    90.days,
    robots_txt:    .respect,
    rate_limit:    2.per_second
)
@stealth(profile: .chrome_windows, evasions: .all)
fn main() {
    var browser = Browser.launch(false)
    var page = browser.new_page()

    // First visit — solve Incapsula challenge (needs ~15-20 seconds)
    print("[HEB] Navigating to HEB homepage to solve Incapsula...")
    page.goto("https://www.heb.com")
    page.wait_for_timeout(15000)

    var title = page.evaluate("document.title")
    print("[HEB] Page title: {title}")

    // Set store location to Grand Parkway 99, ZIP 77406
    print("[HEB] Setting store to ZIP 77406 (Grand Parkway 99)...")
    var set_store_js = read_file("hackthecart/import/tallow/heb_set_store.js")
    set_store_js match {
        Ok(js) -> { page.evaluate(js) }
        Err(e) -> { print("[HEB] Could not load store JS: {e}") }
    }
    page.wait_for_timeout(1000)

    // Now navigate to a search to verify products load
    print("[HEB] Testing search page with store 77406...")
    page.goto("https://www.heb.com/search?q=milk")
    page.wait_for_timeout(6000)

    var categories = [
        "milk", "eggs", "bread", "chicken", "ground beef", "pork", "turkey",
        "fish", "shrimp", "cheese", "yogurt", "butter", "cream cheese",
        "sour cream", "juice", "water", "soda", "coffee", "tea",
        "cereal", "oatmeal", "rice", "pasta", "beans", "soup", "sauce",
        "salsa", "ketchup", "mustard", "mayonnaise", "hot sauce",
        "chips", "crackers", "cookies", "candy", "chocolate", "ice cream",
        "frozen pizza", "frozen vegetables", "frozen meals", "chicken nuggets",
        "deli meat", "bacon", "sausage", "ham",
        "banana", "apple", "orange", "grapes", "strawberry", "blueberry",
        "avocado", "tomato", "potato", "onion", "lettuce", "broccoli",
        "carrots", "peppers", "cucumber", "garlic", "mushroom", "corn",
        "spinach", "celery",
        "flour", "sugar", "oil", "vinegar", "spices", "salt",
        "peanut butter", "jelly", "honey", "syrup", "nuts", "trail mix",
        "baby food", "diapers", "formula",
        "paper towels", "toilet paper", "trash bags", "detergent",
        "dog food", "cat food",
        "beer", "wine", "tortilla", "hummus", "ramen", "granola",
        "protein bar", "energy drink", "sparkling water", "almond milk",
        "oat milk", "organic milk", "gluten free"
    ]

    // Write the extraction JS to a file so we avoid backslash issues in Tallow strings
    var extract_js = read_file("hackthecart/import/tallow/heb_extract.js")
    extract_js match {
        Ok(js) -> { print("[HEB] Loaded extraction JS") }
        Err(e) -> { print("[HEB] ERROR loading JS: {e}"); return }
    }
    var js_code = extract_js match {
        Ok(v) -> v
        Err(e) -> ""
    }

    var all_lines = []
    var seen_count = 0
    var total_found = 0

    for i in 0..categories.len {
        var cat = categories[i]
        var encoded = cat.replace(" ", "+")
        var url = "https://www.heb.com/search?q={encoded}"

        print("[HEB] [{i+1}/{categories.len}] Searching: {cat}")
        page.goto(url)
        page.wait_for_timeout(4000)

        page.evaluate("window.scrollTo(0, document.body.scrollHeight)")
        page.wait_for_timeout(2000)
        page.evaluate("window.scrollTo(0, document.body.scrollHeight * 2)")
        page.wait_for_timeout(1500)

        var raw_result = page.evaluate(js_code)
        // page.evaluate returns Ok(string) — unwrap it
        var result = raw_result match {
            Ok(v) -> v
            Err(e) -> ""
        }

        if result != "" {
            var pr = tallow.json.parse(result)
            pr match {
                Ok(arr) -> {
                    var count = 0
                    for item in arr {
                        all_lines.push("{item}")
                        count = count + 1
                    }
                    total_found = total_found + count
                    print("[HEB]   Found {count} products (total: {total_found})")
                }
                Err(e) -> {
                    print("[HEB]   No products found")
                }
            }
        }
    }

    // Write output
    var header = "name|brand|price|sale_price|size|image|url|snap"
    var lines = [header]
    for p in all_lines {
        lines.push(p)
    }
    var output = lines.join("\n")
    write_file("hackthecart/import/data/heb_products.csv", output)
    print("[HEB] DONE — {total_found} products saved")
}
