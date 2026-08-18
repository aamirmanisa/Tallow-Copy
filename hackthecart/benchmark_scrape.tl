// TALLOW SCRAPING SPEED BENCHMARK
// How many pages can we fetch + parse in 60 seconds?

@legal(basis: .public_data, purpose: "speed benchmark", personal_data: false, jurisdiction: [.us], robots_txt: .respect, rate_limit: 100.per_second)
@stealth(profile: .chrome_windows, evasions: .all)
fn main() {
    print("=== TALLOW SCRAPING SPEED BENCHMARK ===")

    let pool_result = BrowserPool.create(1, 1000, false)
    let pool = match pool_result {
        Ok(p) -> p
        Err(e) -> { print("Pool failed"); return }
    }
    let page_result = BrowserPool.acquire(pool)
    let page = match page_result {
        Ok(p) -> p
        Err(e) -> { print("Acquire failed"); return }
    }

    // Test: How many pages can we navigate + extract in 60 seconds?
    let urls = [
        "https://hackthecart.com",
        "https://hackthecart.com/search",
        "https://hackthecart.com/browse",
        "https://hackthecart.com/stores",
        "https://hackthecart.com/about",
        "https://hackthecart.com/store/heb",
        "https://hackthecart.com/store/kroger",
        "https://hackthecart.com/categories/dairy",
        "https://hackthecart.com/categories/produce",
        "https://hackthecart.com/categories/meat",
        "https://hackthecart.com/categories/snacks",
        "https://hackthecart.com/categories/beverages",
        "https://hackthecart.com/categories/frozen",
        "https://hackthecart.com/categories/pantry",
        "https://hackthecart.com/categories/bakery",
        "https://hackthecart.com/categories/breakfast",
        "https://hackthecart.com/categories/condiments",
        "https://hackthecart.com/categories/household",
        "https://hackthecart.com/categories/international",
        "https://hackthecart.com/categories/baby",
        "https://hackthecart.com/categories/pet",
        "https://hackthecart.com/store/walmart",
        "https://hackthecart.com/store/target",
        "https://hackthecart.com/store/aldi",
        "https://hackthecart.com/store/costco",
        "https://hackthecart.com/store/wholefoods",
        "https://hackthecart.com/store/sprouts",
        "https://hackthecart.com/store/traderjoes",
        "https://hackthecart.com/store/fiesta",
        "https://hackthecart.com/store/hmart"
    ]

    var pages_done = 0
    var total_elements = 0

    for url in urls {
        page.goto(url)
        page.wait_for_timeout(500)

        let count_result = page.evaluate('document.querySelectorAll("*").length')
        let count = match count_result {
            Ok(n) -> n
            Err(e) -> 0
        }
        total_elements = total_elements + count
        pages_done = pages_done + 1
        print(pages_done)
    }

    print("=== RESULTS ===")
    print(pages_done)
    print(total_elements)
    BrowserPool.shutdown(pool)
}
