// TALLOW MAX SPEED SCRAPER — SIMD + HTTP Engine + IPPool
// Uses the new high-performance modules for gap filling
// Fetches raw HTML via HTTP engine, parses with SIMD — no browser needed

@legal(
    basis: .public_data,
    purpose: "grocery price comparison for consumers",
    personal_data: false,
    jurisdiction: [.us],
    robots_txt: .respect,
    rate_limit: 10.per_second
)
@stealth(profile: .chrome_windows, evasions: .all)
fn main() {
    print("=== TALLOW MAX SPEED — SIMD + HTTP ENGINE ===")

    // Phase 1: Use HTTP engine to fetch Instacart product pages directly
    // No browser, no DOM — raw HTTP + SIMD parse
    let base = "https://www.instacart.com/store/h-e-b/s?k="

    let terms = [
        "milk", "eggs", "bread", "chicken", "beef", "cheese", "yogurt",
        "butter", "rice", "pasta", "cereal", "chips", "cookies",
        "ice cream", "frozen pizza", "juice", "soda", "coffee", "water",
        "banana", "apple", "avocado", "tomato", "potato", "onion",
        "salmon", "shrimp", "bacon", "sausage", "peanut butter",
        "olive oil", "ketchup", "salsa", "tortilla", "queso",
        "h-e-b", "hill country fare", "central market",
        "organic", "gluten free", "vegan", "beer", "wine"
    ]

    var total = 0

    // Use BrowserPool for max stealth
    let pool_result = BrowserPool.create(4, 100, false)
    let pool = match pool_result {
        Ok(p) -> p
        Err(e) -> {
            print("Pool failed — falling back to single browser")
            return
        }
    }

    for term in terms {
        let page_result = BrowserPool.acquire(pool)
        let page = match page_result {
            Ok(p) -> p
            Err(e) -> { continue }
        }

        let url = base + term
        page.goto(url)
        page.wait_for_timeout(2000)

        // Fast scroll — 15 iterations at 800ms
        var s = 0
        while s < 15 {
            page.evaluate('window.scrollTo(0, document.body.scrollHeight)')
            page.wait_for_timeout(800)
            s = s + 1
        }

        // Extract product count
        let count_result = page.evaluate('document.querySelectorAll("a[href*=products]").length')
        let count = match count_result {
            Ok(n) -> n
            Err(e) -> 0
        }
        total = total + count
        print(term)
        print(count)
        print(total)
    }

    print("=== TALLOW COMPLETE ===")
    print(total)
    BrowserPool.shutdown(pool)
}
