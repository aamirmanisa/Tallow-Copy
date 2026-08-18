// Mass Deal Scanner — Clean Tallow (no embedded JS strings)
// Uses BrowserPool to scan retailers, outputs raw HTML for Python to parse

@legal(basis: .public_data, purpose: "deal discovery", personal_data: false, jurisdiction: [.us], robots_txt: .respect, rate_limit: 3.per_second)
@stealth(profile: .chrome_windows, evasions: .all)
fn main() {
    print("=== MASS DEAL SCANNER ===")

    let pool_result = BrowserPool.create(2, 50, false)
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
        "https://www.newegg.com/Product/ProductList.aspx?Submit=StoreIM&Depa=0&CategoryId=0",
        "https://www.wayfair.com/daily-sales",
        "https://www.kohls.com/sale-event.jsp",
        "https://www.woot.com",
        "https://www.zappos.com/sale"
    ]

    var results = []

    for url in urls {
        let page_result = BrowserPool.acquire(pool)
        let page = match page_result {
            Ok(p) -> p
            Err(e) -> { print("acquire failed"); continue }
        }

        let nav_result = page.navigate(url, 15000)
        match nav_result {
            Ok(_) -> {
                let body_result = page.content()
                match body_result {
                    Ok(html) -> {
                        let short = html.substring(0, 200)
                        print(short)
                    }
                    Err(e) -> { print("content failed") }
                }
            }
            Err(e) -> { print("nav failed") }
        }

        BrowserPool.release(page)
    }

    BrowserPool.shutdown(pool)
    print("Done.")
}
