// TALLOW i18n FULL SITE TEST
// Tests every page in both EN and ES

@legal(basis: .public_data, purpose: "site testing", personal_data: false, jurisdiction: [.us], robots_txt: .respect, rate_limit: 10.per_second)
@stealth(profile: .chrome_windows, evasions: .all)
fn main() {
    print("=== TALLOW i18n SITE TEST ===")

    let pool_result = BrowserPool.create(1, 100, false)
    let pool = match pool_result {
        Ok(p) -> p
        Err(e) -> { print("Pool failed"); return }
    }
    let page_result = BrowserPool.acquire(pool)
    let page = match page_result {
        Ok(p) -> p
        Err(e) -> { print("Acquire failed"); return }
    }

    // Test 1: Homepage EN
    print("")
    print("=== TEST 1: Homepage EN ===")
    page.goto("https://hackthecart.com")
    page.wait_for_timeout(3000)
    let en_h1 = match page.evaluate('document.querySelector("h1").textContent.substring(0,30)') {
        Ok(v) -> v
        Err(e) -> "FAILED"
    }
    print(en_h1)

    // Test 2: Switch to ES
    print("")
    print("=== TEST 2: Switch to ES ===")
    let switch_result = match page.evaluate('window.htcSetLocale("es"); document.querySelector("h1").innerHTML.substring(0,40)') {
        Ok(v) -> v
        Err(e) -> "FAILED"
    }
    print(switch_result)

    // Test 3: Check nav translated
    print("")
    print("=== TEST 3: Nav in ES ===")
    let nav_result = match page.evaluate('Array.from(document.querySelectorAll(".masthead-nav a")).map(a=>a.textContent).join(", ")') {
        Ok(v) -> v
        Err(e) -> "FAILED"
    }
    print(nav_result)

    // Test 4: Check stats translated
    print("")
    print("=== TEST 4: Stats in ES ===")
    let stats_result = match page.evaluate('Array.from(document.querySelectorAll(".ks-lbl")).map(s=>s.textContent).join(", ")') {
        Ok(v) -> v
        Err(e) -> "FAILED"
    }
    print(stats_result)

    // Test 5: Check steps translated
    print("")
    print("=== TEST 5: Steps in ES ===")
    let steps_result = match page.evaluate('Array.from(document.querySelectorAll(".how-step h3")).map(h=>h.textContent).join(", ")') {
        Ok(v) -> v
        Err(e) -> "FAILED"
    }
    print(steps_result)

    // Test 6: Check footer translated
    print("")
    print("=== TEST 6: Footer in ES ===")
    let footer_result = match page.evaluate('Array.from(document.querySelectorAll("footer h4")).map(h=>h.textContent).join(", ")') {
        Ok(v) -> v
        Err(e) -> "FAILED"
    }
    print(footer_result)

    // Test 7: Check bottom tabs translated
    print("")
    print("=== TEST 7: Bottom tabs in ES ===")
    let tabs_result = match page.evaluate('Array.from(document.querySelectorAll(".tab-label")).map(s=>s.textContent).join(", ")') {
        Ok(v) -> v
        Err(e) -> "FAILED"
    }
    print(tabs_result)

    // Test 8: Check edition line
    print("")
    print("=== TEST 8: Edition line ES ===")
    let edition_result = match page.evaluate('document.querySelector(".edition span").textContent.substring(0,30)') {
        Ok(v) -> v
        Err(e) -> "FAILED"
    }
    print(edition_result)

    // Test 9: Switch back to EN
    print("")
    print("=== TEST 9: Switch back to EN ===")
    let en_result = match page.evaluate('window.htcSetLocale("en"); document.querySelector("h1").innerHTML.substring(0,30)') {
        Ok(v) -> v
        Err(e) -> "FAILED"
    }
    print(en_result)

    // Test 10: Search page ES
    print("")
    print("=== TEST 10: Search page ES ===")
    page.goto("https://hackthecart.com/search?lang=es")
    page.wait_for_timeout(3000)
    let search_nav = match page.evaluate('Array.from(document.querySelectorAll(".masthead-nav a")).map(a=>a.textContent).join(", ")') {
        Ok(v) -> v
        Err(e) -> "FAILED"
    }
    print(search_nav)

    // Test 11: Count all [data-i18n] elements
    print("")
    print("=== TEST 11: Total i18n elements ===")
    page.goto("https://hackthecart.com")
    page.wait_for_timeout(2000)
    let count_result = match page.evaluate('document.querySelectorAll("[data-i18n]").length') {
        Ok(v) -> v
        Err(e) -> 0
    }
    print(count_result)

    print("")
    print("=== TALLOW i18n TEST COMPLETE ===")
    BrowserPool.shutdown(pool)
}
