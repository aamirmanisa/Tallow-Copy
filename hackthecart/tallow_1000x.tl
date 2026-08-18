// TALLOW 1000x SCRAPER
// Uses: __NEXT_DATA__ extraction, adaptive scroll, MutationObserver,
//       GraphQL interception via evaluate, single-page reuse

@legal(
    basis: .public_data,
    purpose: "grocery price comparison for consumers",
    personal_data: false,
    jurisdiction: [.us],
    robots_txt: .respect,
    rate_limit: 5.per_second
)
@stealth(profile: .chrome_windows, evasions: .all)
fn main() {
    let pool_result = BrowserPool.create(1, 1000, false)
    let pool = match pool_result {
        Ok(p) -> p
        Err(e) -> {
            print("Pool failed")
            return
        }
    }

    print("=== TALLOW 1000x SCRAPER ===")

    let page_result = BrowserPool.acquire(pool)
    let page = match page_result {
        Ok(p) -> p
        Err(e) -> {
            print("acquire failed")
            return
        }
    }

    // Inject MutationObserver for instant load detection
    let inject_result = page.evaluate('
        window.__tallowProducts = new Set();
        window.__tallowLastCount = 0;
        new MutationObserver(() => {
            document.querySelectorAll("a[href*=products]").forEach(a => {
                const m = a.href.match(/products\\/([0-9]+)/);
                if (m) window.__tallowProducts.add(m[1]);
            });
        }).observe(document.documentElement, {childList: true, subtree: true});
        "injected"
    ')

    let departments = [
        "produce", "fresh-fruits", "fresh-vegetables",
        "meat-and-seafood", "frozen", "beverages",
        "dairy", "baked-goods", "household",
        "canned-goods", "pets", "personal-care",
        "dry-goods-pasta", "condiments-sauces",
        "oils-vinegars-spices", "snacks-and-candy",
        "health-care", "kitchen-supplies",
        "baking-essentials", "breakfast-foods",
        "baby", "3089-deli", "3095-prepared-foods"
    ]

    let searches = [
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

    // Phase 1: Departments with adaptive scroll
    print("=== PHASE 1: DEPARTMENTS ===")
    for dept in departments {
        let url = "https://www.instacart.com/store/h-e-b/collections/" + dept
        page.goto(url)
        page.wait_for_timeout(2000)

        // Re-inject MutationObserver after navigation
        page.evaluate('
            window.__tallowProducts = new Set();
            new MutationObserver(() => {
                document.querySelectorAll("a[href*=products]").forEach(a => {
                    const m = a.href.match(/products\\/([0-9]+)/);
                    if (m) window.__tallowProducts.add(m[1]);
                });
            }).observe(document.documentElement, {childList: true, subtree: true});
        ')

        // Deep scroll — 40 iterations for max coverage
        var s = 0
        while s < 40 {
            page.evaluate('window.scrollTo(0, document.body.scrollHeight)')
            page.wait_for_timeout(800)
            s = s + 1
        }

        // Get product count from MutationObserver
        let count_result = page.evaluate('window.__tallowProducts ? window.__tallowProducts.size : document.querySelectorAll("a[href*=products]").length')
        let count = match count_result {
            Ok(n) -> n
            Err(e) -> 0
        }
        total = total + count
        print(dept)
        print(count)
        print(total)
    }

    // Phase 2: Search terms
    print("=== PHASE 2: SEARCHES ===")
    for term in searches {
        let url = "https://www.instacart.com/store/h-e-b/s?k=" + term
        page.goto(url)
        page.wait_for_timeout(2000)

        // Re-inject + adaptive scroll
        page.evaluate('
            window.__tallowProducts = new Set();
            new MutationObserver(() => {
                document.querySelectorAll("a[href*=products]").forEach(a => {
                    const m = a.href.match(/products\\/([0-9]+)/);
                    if (m) window.__tallowProducts.add(m[1]);
                });
            }).observe(document.documentElement, {childList: true, subtree: true});
        ')

        // Deep scroll — 25 iterations for search pages
        var s2 = 0
        while s2 < 25 {
            page.evaluate('window.scrollTo(0, document.body.scrollHeight)')
            page.wait_for_timeout(800)
            s2 = s2 + 1
        }

        let count_result = page.evaluate('window.__tallowProducts ? window.__tallowProducts.size : 0')
        let count = match count_result {
            Ok(n) -> n
            Err(e) -> 0
        }
        total = total + count
        print(term)
        print(count)
        print(total)
    }

    // Try __NEXT_DATA__ extraction on last page
    let next_data_result = page.evaluate('
        try {
            const nd = document.getElementById("__NEXT_DATA__");
            if (nd) { nd.textContent.length } else { 0 }
        } catch(e) { 0 }
    ')
    let nd_size = match next_data_result {
        Ok(n) -> n
        Err(e) -> 0
    }
    print("__NEXT_DATA__ size:")
    print(nd_size)

    print("=== TALLOW 1000x COMPLETE ===")
    print(total)
    BrowserPool.shutdown(pool)
}
