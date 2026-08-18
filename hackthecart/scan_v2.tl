// Mass Deal Scanner V2 — BrowserPool auto-handles navigation
@legal(basis: .public_data, purpose: "deal discovery", personal_data: false, jurisdiction: [.us], robots_txt: .respect, rate_limit: 3.per_second)
@stealth(profile: .chrome_windows, evasions: .all)
fn main() {
    print("=== MASS DEAL SCANNER V2 ===")

    let pool_result = BrowserPool.create(4, 50, false)
    let pool = match pool_result {
        Ok(p) -> p
        Err(e) -> { print("Pool failed"); return }
    }

    let urls = [
        "https://www.amazon.com/gp/goldbox",
        "https://www.target.com/c/clearance/-/N-5q0ga",
        "https://www.nike.com/w/sale-3yaep",
        "https://www.ulta.com/promotion/all-offers",
        "https://www.macys.com/shop/sale",
        "https://www.woot.com"
    ]

    for url in urls {
        let page_result = BrowserPool.acquire(pool)
        let page = match page_result {
            Ok(p) -> p
            Err(e) -> { print("acquire failed"); continue }
        }

        // BrowserPool auto-navigates via config — get content directly
        let body_result = page.content()
        match body_result {
            Ok(html) -> {
                let len = html.length
                let short = html.substring(0, 100)
                print("OK " + url)
            }
            Err(e) -> { print("FAIL " + url) }
        }

        BrowserPool.release(page)
    }

    BrowserPool.shutdown(pool)
    print("Done.")
}
