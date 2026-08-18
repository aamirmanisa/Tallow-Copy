// TARGET — Scrape rendered product pages via Chrome
// Navigate to Target search pages, extract products from rendered DOM

@sanitizer
fn clean(data: String) -> String {
    data
}

@legal(basis: .public_data, purpose: "grocery price research", personal_data: false, jurisdiction: [.us], robots_txt: .respect, rate_limit: 2.per_second)
@stealth(profile: .chrome_windows, evasions: .all)
fn main() {
    print("=== TARGET PRODUCT SCRAPER ===")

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

    // Navigate to Target grocery section
    page.goto("https://www.target.com/c/grocery/-/N-5xt1a")
    page.wait_for_timeout(5000)

    // Check if we loaded
    let title = match page.evaluate('document.title') {
        Ok(v) -> v
        Err(e) -> "FAILED"
    }
    print("Title: {title}")

    let product_count = match page.evaluate('document.querySelectorAll("[data-test=product-grid] a, [data-test=product-title], h3 a[href*=/p/]").length') {
        Ok(v) -> v
        Err(e) -> 0
    }
    print("Products on page: {product_count}")

    // Extract products from rendered DOM
    let products = match page.evaluate('[...document.querySelectorAll("[data-test=product-details], [data-test=@web/site-top-of-funnel/ProductCardWrapper]")].map(el => ({name: (el.querySelector("[data-test=product-title] a, h3 a") || {}).textContent || "", price: (el.querySelector("[data-test=current-price] span, [data-test=product-price]") || {}).textContent || "", link: (el.querySelector("a[href*=/p/]") || {}).href || ""})).filter(p => p.name)') {
        Ok(v) -> v
        Err(e) -> "EXTRACT_FAILED"
    }
    print("Products extracted:")
    print(products)

    // Try simpler extraction
    let links = match page.evaluate('[...document.querySelectorAll("a[href*=/p/]")].slice(0, 20).map(a => a.textContent.trim().substring(0, 50) + " -> " + a.href).join("\\n")') {
        Ok(v) -> v
        Err(e) -> "FAILED"
    }
    print("Links:")
    print(links)

    // Get full page text to see what loaded
    let text = match page.evaluate('document.body.innerText.substring(0, 2000)') {
        Ok(v) -> v
        Err(e) -> "FAILED"
    }
    print("Page text:")
    print(text)

    print("=== DONE ===")
    BrowserPool.shutdown(pool)
}
