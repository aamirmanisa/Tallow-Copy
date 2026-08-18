// TALLOW HEADED (non-headless) SCRAPER
// Visible Chrome window — bypasses Instacart's headless detection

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
    // false = non-headless (visible browser window)
    let pool_result = BrowserPool.create(2, 100, false)
    let pool = match pool_result {
        Ok(p) -> p
        Err(e) -> {
            print("Pool failed")
            return
        }
    }

    print("=== TALLOW HEADED BROWSER ===")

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
        let page_result = BrowserPool.acquire(pool)
        match page_result {
            Ok(page) -> {
                let url = "https://www.instacart.com/store/h-e-b/s?k=" + term
                page.goto(url)
                page.wait_for_timeout(2500)

                // Deep scroll
                var s = 0
                while s < 20 {
                    page.evaluate('window.scrollTo(0, document.body.scrollHeight)')
                    page.wait_for_timeout(1000)
                    s = s + 1
                }

                let count_result = page.evaluate('document.querySelectorAll("a[href*=products]").length')
                match count_result {
                    Ok(n) -> {
                        total = total + n
                        print(term)
                        print(n)
                        print(total)
                    }
                    Err(e) -> {
                        print(term)
                        print("eval failed")
                    }
                }
            }
            Err(e) -> {
                print("acquire failed, skipping")
            }
        }
    }

    print("=== DONE ===")
    print(total)
}
