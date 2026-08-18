// TALLOW SINGLE-PAGE SCRAPER — avoids pool acquire/release issues
// Uses one Page for all terms — reuses the same browser tab

@legal(
    basis: .public_data,
    purpose: "grocery price comparison for consumers",
    personal_data: false,
    jurisdiction: [.us],
    robots_txt: .respect,
    rate_limit: 2.per_second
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

    print("=== TALLOW SINGLE-PAGE HEADED ===")

    let page_result = BrowserPool.acquire(pool)
    let page = match page_result {
        Ok(p) -> p
        Err(e) -> {
            print("acquire failed")
            return
        }
    }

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

    for term in terms {
        let url = "https://www.instacart.com/store/h-e-b/s?k=" + term
        page.goto(url)
        page.wait_for_timeout(2500)

        var s = 0
        while s < 20 {
            page.evaluate('window.scrollTo(0, document.body.scrollHeight)')
            page.wait_for_timeout(1000)
            s = s + 1
        }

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
