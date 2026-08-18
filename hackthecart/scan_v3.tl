// Mass Deal Scanner V3 — Correct BrowserPool API
@legal(basis: .public_data, purpose: "deal discovery", personal_data: false, jurisdiction: [.us], robots_txt: .respect, rate_limit: 3.per_second)
@stealth(profile: .chrome_windows, evasions: .all)
fn main() {
    print("=== MASS DEAL SCANNER V3 ===")

    let pool_result = BrowserPool.create(4, 50, false)
    let pool = match pool_result {
        Ok(p) -> p
        Err(e) -> { print("Pool failed: " + e); return }
    }

    let urls = [
        "https://www.amazon.com/gp/goldbox",
        "https://www.target.com/c/clearance/-/N-5q0ga", 
        "https://www.nike.com/w/sale-3yaep",
        "https://www.ulta.com/promotion/all-offers",
        "https://www.woot.com",
        "https://www.zappos.com/sale"
    ]

    var count = 0

    for url in urls {
        let page_result = BrowserPool.acquire(pool)
        let page = match page_result {
            Ok(p) -> p
            Err(e) -> { print("⛔ pool busy, retrying..."); continue }
        }

        page.goto(url)
        page.wait_for_timeout(4000)

        let title_result = page.evaluate("document.title")
        match title_result {
            Ok(t) -> {
                print("✅ " + t)
                count = count + 1
            }
            Err(e) -> { print("❌ eval failed") }
        }

        BrowserPool.release(page)
    }

    BrowserPool.shutdown(pool)
    print("Done: " + "pages")
}
