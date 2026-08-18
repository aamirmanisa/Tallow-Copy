// H-E-B MAX POWER — Tallow Browser Engine
// 4 stealth Chrome instances, deep scroll, legal compliance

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
    let pool_result = BrowserPool.create(4, 50, false)
    let pool = match pool_result {
        Ok(p) -> p
        Err(e) -> {
            print("Pool failed")
            return
        }
    }

    print("=== TALLOW H-E-B MAX POWER ===")

    let urls = [
        "https://www.instacart.com/store/h-e-b/collections/produce",
        "https://www.instacart.com/store/h-e-b/collections/meat-and-seafood",
        "https://www.instacart.com/store/h-e-b/collections/frozen",
        "https://www.instacart.com/store/h-e-b/collections/beverages",
        "https://www.instacart.com/store/h-e-b/collections/dairy"
    ]

    var total = 0

    for url in urls {
        let page_result = BrowserPool.acquire(pool)
        let page = match page_result {
            Ok(p) -> p
            Err(e) -> {
                print("acquire failed")
                continue
            }
        }

        page.goto(url)
        page.wait_for_timeout(3000)

        var i = 0
        while i < 20 {
            page.evaluate('window.scrollTo(0, document.body.scrollHeight)')
            page.wait_for_timeout(1200)
            i = i + 1
        }

        let count_result = page.evaluate('document.querySelectorAll("a[href*=products]").length')
        let count = match count_result {
            Ok(n) -> n
            Err(e) -> 0
        }
        total = total + count
        print(url)
        print(count)
    }

    print("=== DONE ===")
    print(total)
    BrowserPool.shutdown(pool)
}
